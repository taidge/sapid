//! Shared IME composition lifecycle and controlled value reconciliation for
//! bounded draft inputs (`DateInput` and `TimeInput`).
//!
//! Parsing, formatting, bounds/precision validation, rejection policies, and
//! error presentation stay owned by each widget.
use crate::appearance::Handlers;
use crate::composite::{Callback, Observers};
use crate::state::{Control, Dirty};
use glory::render::{Event, EventKind, InputEdit, InputEditRejection, NodeId};
use glory::ui::{Result, WeakScope};
use glory::{Cage, Scope, Vary};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub(crate) trait DraftSpec: 'static {
    type Value: Copy + PartialEq + 'static;
    type Status: Copy + PartialEq + 'static;
    type Draft: Clone + PartialEq + 'static;

    const MAX_BYTES: usize;
    const TOO_LONG: Self::Status;
    const INVALID: Self::Status;

    fn writable(&self) -> Result<bool>;
    fn current(&self) -> Result<Self::Value>;
    fn accepted_value(&self) -> Result<Self::Value>;
    fn format(&self, value: Self::Value) -> String;
    fn valid_status(&self, value: Self::Value) -> Self::Status;
    fn classify(&self, value: &str) -> Result<Self::Status>;
    fn proposal(status: Self::Status) -> Option<Self::Value>;
    fn make_draft(text: String, status: Self::Status) -> Self::Draft;
    fn draft_parts(draft: &Self::Draft) -> (&str, Self::Status);
}

pub(crate) struct DraftCallbacks<S: DraftSpec> {
    pub changed: Option<Box<dyn FnMut(S::Value)>>,
    pub committed: Option<Box<dyn FnMut(S::Value)>>,
    pub draft_changed: Option<Box<dyn FnMut(S::Draft)>>,
    pub rejected: Option<Box<dyn FnMut(S::Status)>>,
}

struct Pending<V, St> {
    text: String,
    status: St,
    proposal: Option<V>,
    baseline: V,
    commit: bool,
}

pub(crate) struct DraftSession<S: DraftSpec> {
    owner: glory::core::InstanceId,
    weak: WeakScope,
    live: Cell<bool>,
    control: Control<S::Value>,
    draft: Cage<S::Draft>,
    dirty: Dirty,
    spec: S,
    pending: RefCell<Option<Pending<S::Value, S::Status>>>,
    composing: Cell<bool>,
    composition_base: Cell<Option<S::Value>>,
    ended: Cell<bool>,
    echo: RefCell<Option<(u64, String)>>,
    changed: Callback<S::Value>,
    committed: Callback<S::Value>,
    draft_changed: Callback<S::Draft>,
    rejected: Callback<S::Status>,
}

impl<S: DraftSpec> DraftSession<S> {
    pub fn new(
        scope: &Scope,
        control: Control<S::Value>,
        spec: S,
        callbacks: DraftCallbacks<S>,
    ) -> Result<(Rc<Self>, String)> {
        let initial = spec.accepted_value()?;
        let initial_text = spec.format(initial);
        let draft = scope.cage(S::make_draft(
            initial_text.clone(),
            spec.valid_status(initial),
        ));
        let session = Rc::new(Self {
            owner: scope.id(),
            weak: scope.downgrade(),
            live: Cell::new(true),
            control,
            draft,
            dirty: Dirty::new(scope),
            spec,
            pending: RefCell::new(None),
            composing: Cell::new(false),
            composition_base: Cell::new(None),
            ended: Cell::new(false),
            echo: RefCell::new(None),
            changed: Callback::new(callbacks.changed),
            committed: Callback::new(callbacks.committed),
            draft_changed: Callback::new(callbacks.draft_changed),
            rejected: Callback::new(callbacks.rejected),
        });
        let cleanup = Rc::downgrade(&session);
        scope.on_cleanup(move || {
            if let Some(session) = cleanup.upgrade() {
                session.retire();
            }
        })?;
        Ok((session, initial_text))
    }

    pub fn draft(&self) -> Cage<S::Draft> {
        self.draft
    }

    pub fn source(&self) -> &Vary<S::Value> {
        &self.control.source
    }

    pub fn ensure(&self) -> Result {
        if self.live.get() && self.owner.is_alive() {
            Ok(())
        } else {
            Err(glory::ui::Error::Gone)
        }
    }

    pub fn report(&self, result: Result) {
        if let Err(error) = result
            && let Some(scope) = self.weak.upgrade()
        {
            scope.report_error(error);
        }
    }

    fn reject(&self, reason: S::Status) -> Result {
        self.rejected.emit(self.owner, reason);
        self.ensure()?;
        let value = self.spec.current()?;
        let text = self.spec.format(value);
        let draft = S::make_draft(text.clone(), reason);
        self.draft.try_revise(|d| *d = draft.clone())?;
        self.draft_changed.emit(self.owner, draft);
        self.ensure()?;
        self.pending.borrow_mut().replace(Pending {
            text,
            status: reason,
            proposal: Some(value),
            baseline: value,
            commit: false,
        });
        self.dirty.touch()
    }

    fn edit(&self, edit: &InputEdit) -> Result {
        self.ensure()?;
        if !self.spec.writable()? {
            return Ok(());
        }
        let InputEdit::Value {
            value,
            revision,
            composing,
            ..
        } = edit
        else {
            return self.reject(match edit {
                InputEdit::Rejected {
                    reason: InputEditRejection::TooLong,
                    ..
                } => S::TOO_LONG,
                _ => S::INVALID,
            });
        };
        if *composing {
            if self.composition_base.get().is_none() {
                self.composition_base.set(Some(self.spec.current()?));
            }
            self.composing.set(true);
            return Ok(());
        }
        let echo = self.echo.borrow_mut().take();
        if echo
            .as_ref()
            .is_some_and(|(r, v)| r == revision && v == value)
        {
            return Ok(());
        }
        let ended = self.ended.replace(false) || self.composing.replace(false);
        self.composing.set(false);
        let baseline = self.spec.current()?;
        let parsed = self.spec.classify(value)?;
        self.ensure()?;
        let proposal = S::proposal(parsed);
        let draft = S::make_draft(value.clone(), parsed);
        self.draft.try_revise(|d| *d = draft.clone())?;
        self.pending.borrow_mut().replace(Pending {
            text: value.clone(),
            status: parsed,
            proposal,
            baseline,
            commit: false,
        });
        self.draft_changed.emit(self.owner, draft);
        self.ensure()?;
        if let Some(next) = proposal {
            self.control.accept(&next)?;
            self.changed.emit(self.owner, next);
            self.ensure()?;
        }
        self.dirty.touch()?;
        if ended {
            self.echo.borrow_mut().replace((*revision, value.clone()));
        }
        Ok(())
    }

    fn commit(&self, value: &str) -> Result {
        self.ensure()?;
        if self.composing.get() || !self.spec.writable()? {
            return Ok(());
        }
        if value.len() > S::MAX_BYTES {
            return self.reject(S::TOO_LONG);
        }
        let draft = self.draft.try_get()?;
        let parsed = {
            let (text, status) = S::draft_parts(&draft);
            if text == value {
                status
            } else {
                self.spec.classify(value)?
            }
        };
        self.ensure()?;
        let Some(next) = S::proposal(parsed) else {
            self.rejected.emit(self.owner, parsed);
            self.ensure()?;
            self.pending.borrow_mut().replace(Pending {
                text: value.to_owned(),
                status: parsed,
                proposal: None,
                baseline: self.spec.current()?,
                commit: false,
            });
            return self.dirty.touch();
        };
        self.control.accept(&next)?;
        self.pending.borrow_mut().replace(Pending {
            text: value.to_owned(),
            status: parsed,
            proposal: Some(next),
            baseline: self.spec.current()?,
            commit: true,
        });
        self.committed.emit(self.owner, next);
        self.ensure()?;
        self.dirty.touch()
    }

    pub fn choose(&self, next: S::Value) -> Result<bool> {
        self.ensure()?;
        if !self.spec.writable()? {
            return Ok(false);
        }
        let baseline = self.spec.current()?;
        let text = self.spec.format(next);
        let status = self.spec.valid_status(next);
        let draft = S::make_draft(text.clone(), status);
        self.draft.try_revise(|old| *old = draft.clone())?;
        self.pending.borrow_mut().replace(Pending {
            text,
            status,
            proposal: Some(next),
            baseline,
            commit: true,
        });
        self.draft_changed.emit(self.owner, draft);
        self.ensure()?;
        self.control.accept(&next)?;
        self.changed.emit(self.owner, next);
        self.ensure()?;
        self.dirty.touch()?;
        Ok(self.control.source.try_get()? == next)
    }

    pub fn event(&self, event: &Event) -> Result {
        match event {
            Event::InputEdit(edit) => self.edit(edit),
            Event::Commit { value, .. } => self.commit(value),
            Event::Composition { active } => {
                self.composing.set(*active);
                self.ended.set(!active);
                if *active {
                    self.composition_base.set(Some(self.spec.current()?));
                    self.echo.borrow_mut().take();
                } else {
                    self.composition_base.set(None);
                    self.dirty.touch()?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn attach_input(
        self: &Rc<Self>,
        scope: &Scope,
        mut input: glory::ui::Input,
        handlers: &mut Handlers,
    ) -> Result<glory::ui::Input> {
        for kind in [
            EventKind::InputEdit,
            EventKind::Commit,
            EventKind::Composition,
        ] {
            let session = self.clone();
            let observers = Observers::new(handlers.remove(&kind).unwrap_or_default());
            let cleanup = observers.clone();
            scope.on_cleanup(move || cleanup.clear())?;
            input = input.on(kind, move |event| {
                if session.ensure().is_ok() {
                    session.report(session.event(&event));
                    observers.emit(session.owner, event);
                }
            });
        }
        for (kind, mut extra) in std::mem::take(handlers) {
            let owner = scope.id();
            input = input.on(kind, move |event| {
                crate::appearance::observe(&mut extra, owner, event)
            });
        }
        Ok(input)
    }

    pub fn bind_reconciliation(self: &Rc<Self>, scope: &Scope, node: NodeId) -> Result {
        let owner = scope.downgrade();
        let weak = Rc::downgrade(self);
        let mut previous = self.spec.accepted_value()?;
        scope.effect(move || {
            let (Some(session), Some(scope)) = (weak.upgrade(), owner.upgrade()) else {
                return;
            };
            let result = (|| -> Result {
                let edited = session.dirty.take();
                let value = session.spec.accepted_value()?;
                let external = value != previous;
                if session.composing.get() {
                    if external && session.composition_base.get() != Some(value) {
                        scope.set_input_value(node, session.spec.format(value))?;
                        previous = value;
                        session.pending.borrow_mut().take();
                    }
                    return Ok(());
                }
                if edited || external {
                    let pending = session.pending.borrow_mut().take();
                    let desired = match pending {
                        Some(p)
                            if !p.commit
                                && (p.proposal == Some(value)
                                    || p.proposal.is_none() && p.baseline == value) =>
                        {
                            S::make_draft(p.text, p.status)
                        }
                        _ => S::make_draft(
                            session.spec.format(value),
                            session.spec.valid_status(value),
                        ),
                    };
                    let (desired_text, _) = S::draft_parts(&desired);
                    scope.set_input_value(node, desired_text.to_owned())?;
                    if session.draft.try_with(|old| *old != desired)? {
                        session.draft.try_revise(|old| *old = desired)?;
                    }
                    previous = value;
                }
                Ok(())
            })();
            session.report(result);
        });
        Ok(())
    }

    fn retire(&self) {
        self.live.set(false);
        self.composition_base.set(None);
        self.pending.borrow_mut().take();
        self.echo.borrow_mut().take();
        self.changed.clear();
        self.committed.clear();
        self.draft_changed.clear();
        self.rejected.clear();
    }
}
