use glory::ui::{Widget, widget};

pub fn demo() -> impl Widget {
    widget(|scope| {
        let source = scope.cage("# A little room to think\n\nWrite in **Markdown**, with a live preview beside you.\n\n- [x] Keep the original source\n- [ ] Make room for the next idea\n\n| Area | Status |\n| --- | --- |\n| Editing | In progress |\n\n```rust\nlet idea = \"something worth writing\";\n```\n".to_owned());
        let readonly = scope.cage(false);
        let enabled = scope.cage(true);
        glory::ui::col()
            .fill((
                sapid::markdown_editor()
                    .value(source)
                    .readonly(readonly)
                    .enabled(enabled)
                    .name("Notes")
                    .placeholder("Write in Markdown…")
                    .on_value_change(move |next| source.revise(|value| *value = next)),
                glory::ui::row().class("fixture-actions").fill((
                    sapid::button()
                        .label("Toggle read only")
                        .on_press(move || readonly.revise(|value| *value = !*value)),
                    sapid::button()
                        .label("Toggle enabled")
                        .on_press(move || enabled.revise(|value| *value = !*value)),
                    sapid::button().label("External update").on_press(move || {
                        source.revise(|value| {
                            *value = "# Updated externally\n\nContent from the application.".into()
                        })
                    }),
                )),
                glory::ui::text().class("accepted-source").content(source),
            ))
            .show_in(scope)
    })
}

/// Shared by the consecutive server renders and the browser adoption check.
pub fn adoption_fixture() -> impl Widget {
    glory::ui::col().fill((
        sapid::markdown_editor()
            .name("First editor")
            .default_value("First draft"),
        sapid::markdown_editor()
            .name("Second editor")
            .default_value("Second draft"),
    ))
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;
    thread_local! { static APP: RefCell<Option<glory::web::WebApp>> = const { RefCell::new(None) }; }
    #[wasm_bindgen(start)]
    pub fn start() -> Result<(), JsValue> {
        let root = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("app"))
            .ok_or_else(|| JsValue::from_str("Missing #app"))?;
        let app = if root.has_attribute("data-adopt") {
            glory::web::hydrate(root, super::adoption_fixture())
                .map_err(|error| JsValue::from_str(&error.to_string()))?
        } else {
            glory::web::launch(root, super::demo())
                .map_err(|error| JsValue::from_str(&error.to_string()))?
        };
        APP.with(|value| *value.borrow_mut() = Some(app));
        Ok(())
    }
}
