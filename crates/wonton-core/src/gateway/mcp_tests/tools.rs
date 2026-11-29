//! 工具的暴露和经网关的调用。

use rmcp::model::CallToolRequestParams;
use serde_json::json;

use super::{start, text};
use crate::plugin::Permission;

#[tokio::test]
async fn agents_with_the_tools_permission_use_the_bus_through_the_gateway() {
    let home = start(Some(vec![Permission::Tools])).await;
    let agent = home.agent().await;
    let tools = agent.peer().list_all_tools().await.unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert!(names.contains(&"wonton__list_plugins"), "{names:?}");
    assert!(names.contains(&"app-example-notes__search"), "{names:?}");
    let request = CallToolRequestParams::new("app-example-notes__search")
        .with_arguments(json!({"name": "x"}).as_object().cloned().unwrap());
    let result = agent.peer().call_tool(request).await.unwrap();
    assert_eq!(text(&result), "找到 x.txt");
}
