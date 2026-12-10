//! Shared passive list-option row presentation for choice controls.
use crate::{SelectCheckPosition, SelectOptionContent};
use glory::style::{Color, Display, Length, Style};
use glory::ui::Widget;
use glory::{Bond, Scope};

pub(crate) fn option_check(
    scope: &Scope,
    checked: Bond<bool>,
    aligned: bool,
    class: &str,
) -> glory::ui::Text {
    glory::ui::text()
        .class(class.to_owned())
        .content(scope.bond(move || {
            if checked.get() {
                "✓".to_owned()
            } else {
                String::new()
            }
        }))
        .style(scope.bond(move || {
            Style::new()
                .display(if checked.get() || aligned {
                    Display::Block
                } else {
                    Display::None
                })
                .width(Length::Px(16.))
        }))
}

pub(crate) struct OptionRow<'a> {
    pub label: &'a str,
    pub content: Option<&'a SelectOptionContent>,
    pub check_position: SelectCheckPosition,
    pub aligned_labels: bool,
    pub checked: Bond<bool>,
    pub check_class: &'a str,
    pub leading_class: &'a str,
    pub label_class: &'a str,
    pub description_class: &'a str,
    pub trailing_class: &'a str,
    pub description_color: Option<Color>,
}

pub(crate) fn option_row(
    scope: &Scope,
    button: glory::ui::Button,
    row_spec: OptionRow<'_>,
) -> glory::ui::Button {
    let OptionRow {
        label,
        content,
        check_position,
        aligned_labels,
        checked,
        check_class,
        leading_class,
        label_class,
        description_class,
        trailing_class,
        description_color,
    } = row_spec;
    if content.is_none() && check_position == SelectCheckPosition::Hidden {
        return button;
    }
    let check = || option_check(scope, checked, aligned_labels, check_class);
    let mut row: Vec<Box<dyn Widget>> = Vec::with_capacity(5);
    if check_position == SelectCheckPosition::Left {
        row.push(Box::new(check()));
    }
    if let Some(value) = content.and_then(|c| c.leading.as_ref()) {
        row.push(Box::new(
            glory::ui::text()
                .class(leading_class.to_owned())
                .content(value.clone()),
        ));
    }
    row.push(Box::new(
        glory::ui::text()
            .class(label_class.to_owned())
            .content(label.to_owned()),
    ));
    if let Some(value) = content.and_then(|c| c.description.as_ref()) {
        let mut text = glory::ui::text()
            .class(description_class.to_owned())
            .content(value.clone());
        if let Some(color) = description_color {
            text = text.style(Style::new().color(color));
        }
        row.push(Box::new(text));
    }
    if let Some(value) = content.and_then(|c| c.trailing.as_ref()) {
        row.push(Box::new(
            glory::ui::text()
                .class(trailing_class.to_owned())
                .content(value.clone()),
        ));
    }
    if check_position == SelectCheckPosition::Right {
        row.push(Box::new(check()));
    }
    button
        .label("")
        .name(label.to_owned())
        .fill(glory::ui::group().fill(row))
}
