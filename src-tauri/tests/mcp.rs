#![cfg(windows)]
use pantrypal_lib::{
    mcp,
    persistence::{Database, StorageState},
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

#[test]
#[ignore = "launched by stdio_recipe_to_shopping with an isolated database"]
fn mcp_child() {
    let path = std::path::PathBuf::from(std::env::var_os("PANTRYPAL_MCP_TEST_DIR").unwrap());
    let db = tauri::async_runtime::block_on(Database::open(&path)).unwrap();
    let mut context = tauri::generate_context!();
    context.set_default_window_icon(Some(tauri::image::Image::new_owned(vec![0; 4], 1, 1)));
    context.config_mut().app.windows.clear();
    tauri::Builder::default()
        .any_thread()
        .manage(StorageState(Ok(db)))
        .setup(|app| Ok(mcp::start(app)?))
        .run(context)
        .unwrap();
}

#[test]
fn stdio_recipe_to_shopping() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "mcp_child", "--nocapture"])
        .env("PANTRYPAL_MCP_TEST_DIR", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input_pipe = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    // Discard the Rust harness banner before the first JSON-RPC response.
    let mut receive = || -> Value {
        let line = lines
            .by_ref()
            .map(Result::unwrap)
            .find(|line| line.contains('{'))
            .unwrap();
        serde_json::from_str(&line[line.find('{').unwrap()..]).unwrap()
    };
    input_pipe.write_all(br#"bad
{"jsonrpc":"2.0","id":0,"method":"tools/list"}
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":"a","method":"ping"}
"#).unwrap();
    assert_eq!(receive()["error"]["code"], -32700);
    assert_eq!(receive()["error"]["code"], -32002);
    assert_eq!(receive()["result"]["serverInfo"]["name"], "pantrypal");
    assert_eq!(receive()["id"], "a");
    input_pipe
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}
"#,
        )
        .unwrap();
    let discovery = receive();
    assert_eq!(discovery["result"]["tools"].as_array().unwrap().len(), 50);
    let mut index = 1;
    let mut call = |name: &str, args: Value, failed: bool| -> Value {
        index += 1;
        let request = json!({"jsonrpc":"2.0","id":index,"method":"tools/call","params":{"name":name,"arguments":args}});
        writeln!(input_pipe, "{request}").unwrap();
        let reply = receive();
        assert_eq!(reply["id"], index);
        let result = &reply["result"];
        assert_eq!(result["isError"], failed, "{name}: {result}");
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    call("arbitrary_sql", json!({}), true);
    call("get_catalog", json!({"path":"x"}), true);
    let input =
        json!({"name":"Test millet","aliases":["Yellow test grain"],"notes":"","seasonMonths":[]});
    let ingredient = call("create_ingredient", json!({"input":input}), false);
    call("create_ingredient", json!({"input":input}), true);
    let hits = call(
        "search_ingredients",
        json!({"query":"Yellow test grain"}),
        false,
    );
    assert_eq!(hits[0]["id"], ingredient["id"]);
    let draft = json!({"title":"Millet bowl","servings":"2","description":"","instructions":"Simmer.","notes":"","tags":[],"customFields":[],
        "ingredients":[{"id":"line1","ingredientId":ingredient["id"],"amount":"1 1/2","unitId":"g","rawText":"1 1/2 g millet","note":"","optional":false},
        {"id":"line2","ingredientId":"ingredient-salt","amount":"","unitId":"to-taste","rawText":"Salt to taste","note":"","optional":true}]});
    let meal = call("save_meal_draft", json!({"input":draft}), false);
    assert_eq!(
        meal["ingredients"][0]["quantity"],
        json!({"numerator":3,"denominator":2})
    );
    assert!(meal["ingredients"][1]["quantity"].is_null());
    call(
        "save_meal_draft",
        json!({"id":meal["id"],"expectedRevision":99,"input":draft}),
        true,
    );
    call(
        "retire_meal",
        json!({"id":meal["id"],"confirmed":false}),
        true,
    );
    let date = "2026-12-14";
    let week = call("get_week", json!({"date":date}), false);
    let plan = json!({"input":{"weekStart":date,"expectedRevision":week["revision"],"actionId":"test-plan","operation":{"kind":"add","entryId":"one","mealId":meal["id"],"servings":"4"}}});
    call("apply_plan", plan.clone(), false);
    let updated = call("apply_plan", plan, false);
    assert_eq!(updated["entries"].as_array().unwrap().len(), 1);
    assert!(updated.get("library").is_none());
    let list = call("get_shopping", json!({"weekStart":date}), false);
    let refreshed = call(
        "change_shopping",
        json!({"input":{"weekStart":date,"expectedRevision":list["revision"],"actionId":"test-list","operation":{"kind":"refresh"}}}),
        false,
    );
    assert!(
        refreshed["text"].as_str().unwrap().contains("3 g"),
        "{refreshed}"
    );
    let source = json!({
        "sourceUrl":"https://example.com/owned-recipe", "format":"manual", "permitted":true,
        "payload":json!({"title":"Grain salad","servings":"2","ingredients":["½ cup Yellow test grain"],"instructions":"Cook."}).to_string()
    });
    let preview = call("preview_recipe_import", json!({"input":source}), false);
    assert_eq!(
        preview["meal"]["ingredients"][0]["ingredientId"],
        ingredient["id"]
    );
    let mut import = json!({"input":{"source":source,"reviewed":preview["meal"],"actionId":"import1","confirmed":false,"allowDuplicate":false}});
    call("confirm_recipe_import", import.clone(), true);
    import["input"]["confirmed"] = json!(true);
    let saved = call("confirm_recipe_import", import, false);
    assert_eq!(
        saved["ingredients"][0]["rawText"],
        "½ cup Yellow test grain"
    );
    drop(input_pipe);
    assert!(child.wait().unwrap().success());
    tauri::async_runtime::block_on(async {
        let reopened = Database::open(dir.path()).await.unwrap();
        let saved = reopened.meal(meal["id"].as_str().unwrap()).await.unwrap();
        assert_eq!(saved.data.ingredients[0].raw_text, "1 1/2 g millet");
        reopened.close().await;
    });
}
