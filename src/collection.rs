//! Owner-scoped mounted collection, roving focus and explicit-clock typeahead.
//! Only mounted registrations are retained. No business source is enumerated.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use glory::render::{Navigation, NodeId, SemanticId, validate_typeahead};
use glory::ui::Result;
use glory::{Cage, Scope, Vary};

#[derive(Clone, Copy, Debug)]
pub struct CollectionLimits {
    pub items: usize,
    pub label_bytes: usize,
}
impl Default for CollectionLimits {
    fn default() -> Self {
        Self {
            items: 1024,
            label_bytes: 256,
        }
    }
}

/// An opaque registration identity. Reusing a key never reuses this identity.
#[derive(Clone, Debug)]
pub struct CollectionMember {
    collection: Rc<()>,
    serial: u64,
}
impl PartialEq for CollectionMember {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.collection, &other.collection) && self.serial == other.serial
    }
}
impl Eq for CollectionMember {}

#[derive(Clone)]
struct Entry {
    member: CollectionMember,
    key: String,
    reference: Cage<Option<NodeId>>,
    enabled: Vary<bool>,
    label: Vary<String>,
    position: Option<Vary<usize>>,
}
struct Registry {
    entries: Vec<Entry>,
    next: u64,
    closed: bool,
}

/// One current mounted item, never an item from a virtual collection source.
#[derive(Clone, Debug)]
pub struct MountedItem {
    pub member: CollectionMember,
    pub key: String,
    pub node: NodeId,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct Collection {
    registry: Rc<RefCell<Registry>>,
    identity: Rc<()>,
    pulse: Cage<()>,
    owner: glory::core::InstanceId,
    limits: CollectionLimits,
}
fn invalid(message: &'static str) -> glory::ui::Error {
    glory::render::Error::InvalidProps(message).into()
}
impl Collection {
    pub fn new(scope: &Scope, limits: CollectionLimits) -> Result<Self> {
        if !(1..=1024).contains(&limits.items) || !(1..=4096).contains(&limits.label_bytes) {
            return Err(invalid("collection limits exceed the mounted budget"));
        }
        let registry = Rc::new(RefCell::new(Registry {
            entries: Vec::new(),
            next: 0,
            closed: false,
        }));
        let weak = Rc::downgrade(&registry);
        scope.on_cleanup(move || {
            if let Some(registry) = weak.upgrade() {
                let entries = {
                    let mut registry = registry.borrow_mut();
                    registry.closed = true;
                    std::mem::take(&mut registry.entries)
                };
                // Vary/configuration destructors may reenter the application.
                drop(entries);
            }
        })?;
        Ok(Self {
            registry,
            identity: Rc::new(()),
            pulse: scope.cage(()),
            owner: scope.id(),
            limits,
        })
    }

    /// Register explicitly in the item's mounted Owner. The returned token does
    /// not own that Scope; item cleanup immediately removes the registration.
    pub fn register(
        &self,
        scope: &Scope,
        key: impl Into<String>,
        reference: Cage<Option<NodeId>>,
        enabled: impl Into<Vary<bool>>,
        label: impl Into<Vary<String>>,
    ) -> Result<CollectionMember> {
        self.register_inner(
            scope,
            key.into(),
            reference,
            enabled.into(),
            label.into(),
            None,
        )
    }

    /// Explicit keyed-row order. A reordered row keeps its registration and
    /// Owner while keyboard traversal observes its current logical position.
    pub fn register_ordered(
        &self,
        scope: &Scope,
        key: impl Into<String>,
        reference: Cage<Option<NodeId>>,
        enabled: impl Into<Vary<bool>>,
        label: impl Into<Vary<String>>,
        position: impl Into<Vary<usize>>,
    ) -> Result<CollectionMember> {
        self.register_inner(
            scope,
            key.into(),
            reference,
            enabled.into(),
            label.into(),
            Some(position.into()),
        )
    }

    fn register_inner(
        &self,
        scope: &Scope,
        key: String,
        reference: Cage<Option<NodeId>>,
        enabled: Vary<bool>,
        label: Vary<String>,
        position: Option<Vary<usize>>,
    ) -> Result<CollectionMember> {
        if key.len() > 64 {
            return Err(invalid("collection keys exceed 64 bytes"));
        }
        SemanticId::new(&key)?;
        if !self.owner.is_alive() || !scope.id().is_alive() {
            return Err(glory::ui::Error::Gone);
        }
        if self.owner.runtime() != scope.id().runtime() {
            return Err(glory::render::Error::ForeignRuntime.into());
        }
        label.try_with(|label| {
            if label.len() > self.limits.label_bytes {
                Err(invalid("collection label exceeds its byte budget"))
            } else {
                Ok(())
            }
        })??;
        if !self.owner.is_alive() || !scope.id().is_alive() {
            return Err(glory::ui::Error::Gone);
        }
        if reference
            .try_get()?
            .is_some_and(|node| node.runtime() != self.owner.runtime())
        {
            return Err(glory::render::Error::ForeignRuntime.into());
        }
        let member = {
            let mut registry = self.registry.borrow_mut();
            if registry.closed {
                return Err(glory::ui::Error::Gone);
            }
            if registry.entries.len() == self.limits.items
                || registry.entries.iter().any(|entry| entry.key == key)
            {
                return Err(invalid(
                    "duplicate collection key or mounted budget exhausted",
                ));
            }
            let serial = registry
                .next
                .checked_add(1)
                .ok_or_else(|| invalid("collection registration identity exhausted"))?;
            registry.next = serial;
            let member = CollectionMember {
                collection: self.identity.clone(),
                serial,
            };
            registry.entries.push(Entry {
                member: member.clone(),
                key,
                reference,
                enabled,
                label,
                position,
            });
            member
        };
        let weak = Rc::downgrade(&self.registry);
        let retired = member.clone();
        let pulse = self.pulse;
        let cleanup = scope.on_cleanup(move || {
            if let Some(registry) = weak.upgrade() {
                let removed = {
                    let mut registry = registry.borrow_mut();
                    registry
                        .entries
                        .iter()
                        .position(|entry| entry.member == retired)
                        .map(|index| registry.entries.remove(index))
                };
                let changed = removed.is_some();
                drop(removed);
                if changed {
                    let _ = pulse.try_revise(|_| ());
                }
            }
        });
        if let Err(error) = cleanup {
            let removed = {
                let mut registry = self.registry.borrow_mut();
                registry
                    .entries
                    .iter()
                    .position(|entry| entry.member == member)
                    .map(|index| registry.entries.remove(index))
            };
            drop(removed);
            return Err(error.into());
        }
        self.pulse.try_revise(|_| ())?;
        Ok(member)
    }

    fn entries(&self) -> Result<Vec<Entry>> {
        self.pulse.try_get()?;
        if !self.owner.is_alive() {
            return Err(glory::ui::Error::Gone);
        }
        let registry = self.registry.borrow();
        if registry.closed {
            return Err(glory::ui::Error::Gone);
        }
        Ok(registry.entries.clone())
    }
    fn mounted_with<T>(
        &self,
        mut read: impl FnMut(MountedItem, Vary<String>) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut items = Vec::new();
        for (registered, entry) in self.entries()?.into_iter().enumerate() {
            let Some(node) = entry.reference.try_get()? else {
                continue;
            };
            let position = entry
                .position
                .as_ref()
                .map(Vary::try_get)
                .transpose()?
                .unwrap_or(registered);
            let item = MountedItem {
                member: entry.member,
                key: entry.key,
                node,
                enabled: entry.enabled.try_get()?,
            };
            items.push((position, read(item, entry.label)?));
        }
        // Stable sort preserves registration order for equal logical positions.
        items.sort_by_key(|(position, _)| *position);
        Ok(items.into_iter().map(|(_, item)| item).collect())
    }
    pub fn mounted(&self) -> Result<Vec<MountedItem>> {
        self.mounted_with(|item, _| Ok(item))
    }
    pub fn registered_len(&self) -> Result<usize> {
        self.pulse.try_get()?;
        if !self.owner.is_alive() {
            return Err(glory::ui::Error::Gone);
        }
        let registry = self.registry.borrow();
        if registry.closed {
            return Err(glory::ui::Error::Gone);
        }
        Ok(registry.entries.len())
    }
}

/// The tab entry is an intent. Actual focus is observed separately by the host.
#[derive(Clone)]
pub struct RovingFocus {
    collection: Collection,
    current: Cage<Option<CollectionMember>>,
    looping: bool,
}
impl RovingFocus {
    pub fn new(scope: &Scope, collection: Collection, looping: bool) -> Result<Self> {
        if !scope.id().is_alive() {
            return Err(glory::ui::Error::Gone);
        }
        if collection.owner.runtime() != scope.id().runtime() {
            return Err(glory::render::Error::ForeignRuntime.into());
        }
        collection.registered_len()?;
        Ok(Self {
            collection,
            current: scope.cage(None),
            looping,
        })
    }
    pub fn current(&self) -> Result<Option<CollectionMember>> {
        Ok(self.current.try_get()?)
    }
    pub fn is_tab_stop(&self, member: &CollectionMember) -> Result<bool> {
        Ok(self.current()?.as_ref() == Some(member))
    }
    pub fn observe(&self, member: &CollectionMember) -> Result {
        if self
            .collection
            .mounted()?
            .iter()
            .any(|item| &item.member == member && item.enabled)
        {
            self.current
                .try_revise(|current| *current = Some(member.clone()))?;
        }
        Ok(())
    }
    /// Preserve the current entry unless a preferred live enabled key is given
    /// or that entry retired/disabled. This never claims that focus moved.
    pub fn repair(&self, preferred: Option<&str>) -> Result {
        let items = self.collection.mounted()?;
        let current = self.current()?;
        let next = preferred
            .and_then(|key| items.iter().find(|item| item.key == key && item.enabled))
            .or_else(|| {
                items
                    .iter()
                    .find(|item| Some(&item.member) == current.as_ref() && item.enabled)
            })
            .or_else(|| items.iter().find(|item| item.enabled))
            .map(|item| item.member.clone());
        if next != current {
            self.current.try_revise(|current| *current = next)?;
        }
        Ok(())
    }
    pub fn destination(&self, from: NodeId, command: Navigation) -> Result<Option<MountedItem>> {
        let items = self.collection.mounted()?;
        let Some(current) = items.iter().position(|item| item.node == from) else {
            return Ok(None);
        };
        let flags = items.iter().map(|item| item.enabled).collect::<Vec<_>>();
        Ok(
            crate::composite::destination(current, command, &flags, self.looping)
                .map(|index| items[index].clone()),
        )
    }
    pub fn accept(&self, item: &MountedItem) -> Result {
        self.observe(&item.member)
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static HIGHLIGHT_SLOT_WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Registration-identity indexed highlight slots shared by choice listboxes.
/// Reused business keys receive fresh registrations, and retired owners are
/// removed before any stale handle can touch a replacement item.
#[derive(Clone)]
pub(crate) struct HighlightSlots {
    identity: Rc<()>,
    slots: Rc<RefCell<HashMap<u64, Cage<bool>>>>,
    current: Rc<RefCell<Option<CollectionMember>>>,
}

impl HighlightSlots {
    pub fn new(collection: &Collection) -> Self {
        Self {
            identity: collection.identity.clone(),
            slots: Rc::new(RefCell::new(HashMap::new())),
            current: Rc::new(RefCell::new(None)),
        }
    }

    fn write_slot(slot: &Cage<bool>, active: bool) {
        let changed =
            glory::core::untracked(|| slot.try_with(|current| *current != active)).unwrap_or(false);
        if changed && slot.try_revise(|current| *current = active).is_ok() {
            #[cfg(test)]
            HIGHLIGHT_SLOT_WRITES.with(|count| count.set(count.get() + 1));
        }
    }

    pub fn register(
        &self,
        scope: &Scope,
        member: &CollectionMember,
        initial: bool,
    ) -> Result<Cage<bool>> {
        let slot = scope.cage(initial);
        if !Rc::ptr_eq(&member.collection, &self.identity) {
            return Ok(slot);
        }
        self.slots.borrow_mut().insert(member.serial, slot);
        if initial {
            let mut active = self.current.borrow_mut();
            if let Some(previous) = active.replace(member.clone())
                && previous != *member
                && let Some(old_slot) = self.slots.borrow().get(&previous.serial)
            {
                Self::write_slot(old_slot, false);
            }
        }
        let slots = Rc::downgrade(&self.slots);
        let current = Rc::downgrade(&self.current);
        let retired = member.clone();
        scope.on_cleanup(move || {
            if let Some(slots) = slots.upgrade() {
                slots.borrow_mut().remove(&retired.serial);
            }
            if let Some(current) = current.upgrade() {
                let mut active = current.borrow_mut();
                if active.as_ref() == Some(&retired) {
                    *active = None;
                }
            }
        })?;
        Ok(slot)
    }

    pub fn set_active(&self, next: Option<CollectionMember>) {
        let mut active = self.current.borrow_mut();
        if *active == next {
            return;
        }
        let slots = self.slots.borrow();
        if let Some(old) = active.take()
            && Rc::ptr_eq(&old.collection, &self.identity)
            && let Some(slot) = slots.get(&old.serial)
        {
            Self::write_slot(slot, false);
        }
        if let Some(member) = next.as_ref()
            && Rc::ptr_eq(&member.collection, &self.identity)
            && let Some(slot) = slots.get(&member.serial)
        {
            Self::write_slot(slot, true);
        }
        *active = next;
    }

    pub fn bind_cursor(&self, scope: &Scope, cursor: RovingFocus, visible: Vary<bool>) {
        let slots = self.clone();
        scope.structural(move || {
            let next = if visible.get() {
                cursor.current().ok().flatten()
            } else {
                None
            };
            slots.set_active(next);
        });
    }
}

#[cfg(test)]
mod highlight_slot_tests {
    use super::*;
    use glory::ui::{App, Widget};

    #[test]
    fn registration_identity_targets_only_live_owner_and_ignores_reused_key_after_retirement() {
        let app = App::memory();
        let collection = Collection::new(app.scope(), CollectionLimits::default()).unwrap();
        let slots = HighlightSlots::new(&collection);

        let owner_a1 = app.scope().child().unwrap();
        let ref_a1 = owner_a1.cage(None);
        glory::ui::button()
            .label("Alpha 1")
            .node_ref(ref_a1)
            .show_in(&owner_a1)
            .unwrap();
        let member_a1 = collection
            .register(&owner_a1, "a", ref_a1, true, "Alpha 1")
            .unwrap();
        let slot_a1 = slots.register(&owner_a1, &member_a1, false).unwrap();

        let owner_b = app.scope().child().unwrap();
        let ref_b = owner_b.cage(None);
        glory::ui::button()
            .label("Bravo")
            .node_ref(ref_b)
            .show_in(&owner_b)
            .unwrap();
        let member_b = collection
            .register(&owner_b, "b", ref_b, true, "Bravo")
            .unwrap();
        let slot_b = slots.register(&owner_b, &member_b, false).unwrap();

        HIGHLIGHT_SLOT_WRITES.with(|c| c.set(0));
        slots.set_active(Some(member_a1.clone()));
        assert_eq!(HIGHLIGHT_SLOT_WRITES.with(|c| c.get()), 1);
        assert!(slot_a1.get_untracked());
        assert!(!slot_b.get_untracked());

        // Same active registration performs zero slot writes.
        slots.set_active(Some(member_a1.clone()));
        assert_eq!(HIGHLIGHT_SLOT_WRITES.with(|c| c.get()), 1);

        // Switching to Bravo writes at most two slots (old -> false, new -> true).
        slots.set_active(Some(member_b.clone()));
        assert_eq!(HIGHLIGHT_SLOT_WRITES.with(|c| c.get()), 3);
        assert!(!slot_a1.get_untracked());
        assert!(slot_b.get_untracked());

        // Retire first "a" owner and register the same business key again.
        owner_a1.dispose();
        let owner_a2 = app.scope().child().unwrap();
        let ref_a2 = owner_a2.cage(None);
        glory::ui::button()
            .label("Alpha 2")
            .node_ref(ref_a2)
            .show_in(&owner_a2)
            .unwrap();
        let member_a2 = collection
            .register(&owner_a2, "a", ref_a2, true, "Alpha 2")
            .unwrap();
        let slot_a2 = slots.register(&owner_a2, &member_a2, false).unwrap();
        assert_ne!(member_a1, member_a2);

        // Stale registration handle for "a" must not activate the replacement slot.
        HIGHLIGHT_SLOT_WRITES.with(|c| c.set(0));
        slots.set_active(Some(member_a1));
        assert_eq!(HIGHLIGHT_SLOT_WRITES.with(|c| c.get()), 1);
        assert!(!slot_b.get_untracked());
        assert!(!slot_a2.get_untracked());

        // Fresh registration handle activates only the replacement slot.
        slots.set_active(Some(member_a2));
        assert_eq!(HIGHLIGHT_SLOT_WRITES.with(|c| c.get()), 2);
        assert!(slot_a2.get_untracked());
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TypeaheadConfig {
    pub timeout_millis: u64,
    pub query_bytes: usize,
}
impl Default for TypeaheadConfig {
    fn default() -> Self {
        Self {
            timeout_millis: 500,
            query_bytes: 64,
        }
    }
}
/// Only the active bounded query and its last explicit clock are retained.
pub struct Typeahead {
    config: TypeaheadConfig,
    query: String,
    last: Option<u64>,
}
impl Typeahead {
    pub fn new(config: TypeaheadConfig) -> Result<Self> {
        if !(1..=60_000).contains(&config.timeout_millis)
            || !(1..=256).contains(&config.query_bytes)
        {
            return Err(invalid("invalid typeahead timeout or query budget"));
        }
        Ok(Self {
            config,
            query: String::new(),
            last: None,
        })
    }
    pub fn query(&self) -> &str {
        &self.query
    }
    pub fn clear(&mut self) {
        self.query.clear();
        self.last = None;
    }
    pub fn search(
        &mut self,
        collection: &Collection,
        from: NodeId,
        text: &str,
        at_millis: u64,
    ) -> Result<Option<MountedItem>> {
        validate_typeahead(text, at_millis)?;
        if self.last.is_some_and(|last| at_millis < last) {
            return Err(invalid("typeahead clock regressed"));
        }
        let character = text.to_lowercase();
        let expired = self
            .last
            .is_none_or(|last| at_millis - last > self.config.timeout_millis);
        let repeated = !expired && self.query == character;
        let query = if expired || repeated {
            character
        } else {
            format!("{}{character}", self.query)
        };
        if query.len() > self.config.query_bytes {
            return Err(invalid("typeahead query budget exhausted"));
        }
        let candidates = collection.mounted_with(|item, label| {
            let matches = label.try_with(|label| {
                if label.len() > collection.limits.label_bytes {
                    return Err(invalid("collection label exceeds its byte budget"));
                }
                Ok(item.enabled && label.to_lowercase().starts_with(&query))
            })??;
            Ok((item, matches))
        })?;
        // Invalid label/access/clock/budget leaves the previous query untouched.
        let Some(current) = candidates.iter().position(|(item, _)| item.node == from) else {
            return Ok(None);
        };
        let next = if expired || repeated {
            current + 1
        } else {
            current
        };
        let result = (0..candidates.len())
            .map(|offset| (next + offset) % candidates.len())
            .find(|index| candidates[*index].1)
            .map(|index| candidates[index].0.clone());
        self.query = query;
        self.last = Some(at_millis);
        Ok(result)
    }
}
