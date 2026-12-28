use serde_json::json;
use torero::Error;
use torero::commands::{Command, CommandOption, CommandOptionKind, PermissionMask};
use torero::components::{
    Button, ButtonColor, Card, ComponentId, Form, FormField, Menu, MenuChoice,
};
use torero::interactions::Reply;
use torero::messages::MessagePayload;

#[test]
fn action_colors_do_not_set_main() {
    for (color, name) in [
        (ButtonColor::Blue, "blue"),
        (ButtonColor::Red, "red"),
        (ButtonColor::Green, "green"),
    ] {
        let button = Button::colored_action(component_id("choose"), "Choose", color).unwrap();
        assert_eq!(
            serde_json::to_value(button).unwrap(),
            json!({"id":"choose","label":"Choose","color":name})
        );
    }
    let plain = Button::action(component_id("choose"), "Choose").unwrap();
    assert_eq!(
        serde_json::to_value(plain).unwrap(),
        json!({"id":"choose","label":"Choose"})
    );
}

#[test]
fn disabling_link_previews_is_explicit_in_answers_and_message_edits() {
    let answer = Reply::public_message("example").without_previews();
    let edit = MessagePayload::default().without_previews();
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({"content":"example","previews":false})
    );
    assert_eq!(
        serde_json::to_value(edit).unwrap(),
        json!({"previews":false})
    );
    assert_eq!(
        serde_json::to_value(MessagePayload::new("example")).unwrap(),
        json!({"content":"example"})
    );
}

#[test]
fn blank_components_and_ambiguous_links_are_not_valid() {
    assert!(ComponentId::parse("  ").is_err());
    assert!(Button::action(component_id("choose"), " ").is_err());
    assert!(Card::new().text(" ").title("").validate().is_err());
    assert!(Card::new().picture(" ").is_err());
    assert!(Button::link("Open", "https://exam\nple.org").is_err());
}

#[test]
fn card_serializes_the_documented_shape() {
    let card = Card::new()
        .title("High tide")
        .text("14:20 at the harbour")
        .color("#fc2673")
        .expect("valid color")
        .field("Height", "4.2 m");

    assert_eq!(
        serde_json::to_value(card).expect("card serializes"),
        json!({
            "title": "High tide",
            "text": "14:20 at the harbour",
            "color": "#fc2673",
            "fields": [{ "name": "Height", "value": "4.2 m" }]
        })
    );
}

#[test]
fn card_serializes_url_footer_and_picture_when_present() {
    let card = Card::new()
        .title("Tide")
        .url("https://example.com/details")
        .expect("valid card URL")
        .footer("Harbour data")
        .picture("uploaded-picture")
        .expect("valid picture");

    assert_eq!(
        serde_json::to_value(card).expect("card serializes"),
        json!({
            "title": "Tide",
            "url": "https://example.com/details",
            "footer": "Harbour data",
            "picture": "uploaded-picture"
        })
    );
}

#[test]
fn buttons_serialize_as_closed_action_or_link_shapes() {
    let action = Button::main_action(component_id("remind"), "Remind me").expect("valid button");
    let link = Button::link("Full table", "https://example.com").expect("valid link");

    assert_eq!(
        serde_json::to_value(action).expect("action serializes"),
        json!({ "id": "remind", "label": "Remind me", "main": true })
    );
    assert_eq!(
        serde_json::to_value(link).expect("link serializes"),
        json!({ "label": "Full table", "url": "https://example.com" })
    );
}

#[test]
fn menu_serializes_the_documented_shape() {
    let menu = Menu::new(
        component_id("place"),
        Some("Pick a harbour".to_owned()),
        vec![MenuChoice::new("north", "North").expect("valid choice")],
    )
    .expect("valid menu");

    assert_eq!(
        serde_json::to_value(menu).expect("menu serializes"),
        json!({
            "id": "place",
            "hint": "Pick a harbour",
            "choices": [{ "value": "north", "label": "North" }]
        })
    );
}

#[test]
fn form_serializes_the_documented_shape() {
    let form = Form::new(
        component_id("why"),
        "Tell us more",
        vec![FormField::new(component_id("text"), "What happened?", true).expect("valid field")],
    )
    .expect("valid form");

    assert_eq!(
        serde_json::to_value(form).expect("form serializes"),
        json!({
            "id": "why",
            "title": "Tell us more",
            "fields": [{ "id": "text", "label": "What happened?", "long": true }]
        })
    );
}

#[test]
fn interaction_response_serializes_native_fields_and_flags() {
    let response = Reply::private_message("Done")
        .update()
        .with_card(Card::new().title("Result"))
        .with_button(Button::action(component_id("again"), "Run again").expect("valid button"))
        .with_menu(
            Menu::new(
                component_id("place"),
                None,
                vec![MenuChoice::new("north", "North").expect("valid choice")],
            )
            .expect("valid menu"),
        );

    assert_eq!(
        serde_json::to_value(response).expect("response serializes"),
        json!({
            "content": "Done",
            "cards": [{ "title": "Result" }],
            "buttons": [{ "id": "again", "label": "Run again" }],
            "menus": [{ "id": "place", "choices": [{ "value": "north", "label": "North" }] }],
            "private": true,
            "update": true
        })
    );
}

#[test]
fn suggestions_and_working_responses_use_their_wire_flags() {
    assert_eq!(
        serde_json::to_value(Reply::suggestions(Vec::<String>::new())).unwrap(),
        json!({"choices":[]})
    );
    assert_eq!(
        serde_json::to_value(Reply::suggestions(["pink", "blue"])).expect("suggestions serialize"),
        json!({ "choices": ["pink", "blue"] })
    );
    assert_eq!(
        serde_json::to_value(Reply::working()).expect("wait serializes"),
        json!({ "wait": true })
    );
}

#[test]
fn invalid_colors_urls_ids_labels_and_empty_cards_are_rejected() {
    assert!(Card::new().color("red").is_err());
    assert!(Card::new().color("#fff").is_err());
    assert!(Card::new().url("ftp://example.com").is_err());
    assert!(Card::new().url("https://user:pass@example.com").is_err());
    assert!(ComponentId::parse("bad\nid").is_err());
    assert!(Button::action(component_id("x"), "").is_err());

    let response = Reply::default().with_card(Card::new());
    assert!(matches!(response.validate(), Err(Error::InvalidCard)));
}

#[test]
fn menu_choice_count_uses_the_observed_matador_limit() {
    let empty = Menu::new(component_id("menu"), None, Vec::new());
    assert!(matches!(empty, Err(Error::InvalidMenuChoices)));

    let choices = (0..26)
        .map(|index| {
            MenuChoice::new(format!("value-{index}"), format!("Value {index}"))
                .expect("valid choice")
        })
        .collect();
    let too_many = Menu::new(component_id("menu"), None, choices);
    assert!(matches!(too_many, Err(Error::InvalidMenuChoices)));
}

#[test]
fn interaction_response_enforces_documented_component_count_limits() {
    let mut response = Reply::default();
    for _ in 0..11 {
        response = response.with_card(Card::new().title("Card"));
    }
    assert!(matches!(
        response.validate(),
        Err(Error::InteractionComponentLimit {
            component: "cards",
            count: 11,
            limit: 10
        })
    ));
}

#[test]
fn command_options_serialize_the_evidence_shape() {
    let command = Command::chat("poll", "Ask the channel a question")
        .with_option(
            CommandOption::text("question")
                .about("What to ask")
                .required(),
        )
        .with_option(
            CommandOption::text("colour")
                .choices(["pink", "blue"])
                .suggested(),
        )
        .with_option(CommandOption::new("count", CommandOptionKind::Number));

    assert_eq!(
        serde_json::to_value(command).expect("command serializes"),
        json!({
            "name": "poll",
            "about": "Ask the channel a question",
            "options": [
                { "name": "question", "about": "What to ask", "required": true },
                { "name": "colour", "choices": ["pink", "blue"], "suggest": true },
                { "name": "count", "kind": "number" }
            ]
        })
    );
}

#[test]
fn context_commands_and_permission_masks_use_their_wire_shapes() {
    let message = Command::message("inspect", "Inspect this message");
    let person =
        Command::person("profile", "Open this profile").needs(PermissionMask::from_bits(1));

    assert_eq!(
        serde_json::to_value(message).expect("message command serializes"),
        json!({ "name": "inspect", "about": "Inspect this message", "kind": "message" })
    );
    assert_eq!(
        serde_json::to_value(person).expect("person command serializes"),
        json!({
            "name": "profile",
            "about": "Open this profile",
            "kind": "person",
            "needs": "1"
        })
    );
}

fn component_id(value: &str) -> ComponentId {
    ComponentId::parse(value).expect("valid component id")
}
