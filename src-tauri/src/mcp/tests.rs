use super::*;

#[test]
fn discovery_matches_desktop_and_uses_wire_names() {
    let list = tools::list();
    let tools = list["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    let desktop = include_str!("../lib.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("commands::"))
        .map(|s| s.trim_end_matches(','))
        .collect::<Vec<_>>();
    assert_eq!(names.len(), desktop.len());
    for name in desktop {
        assert!(names.contains(&name), "{name}")
    }
    for (name, key) in [
        ("apply_plan", "entryId"),
        ("change_shopping", "itemId"),
        ("change_meal_history", "eventId"),
        ("save_meal_draft", "ingredientId"),
    ] {
        let schema = &tools[names.iter().position(|v| *v == name).unwrap()]["inputSchema"];
        assert_eq!(schema["type"], "object");
        assert!(schema.to_string().contains(key), "{schema}");
    }
}
