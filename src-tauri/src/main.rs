mod git;
mod graphql;

use async_graphql::{EmptyMutation, EmptySubscription, Schema};
use graphql::{AppState, QueryRoot};
use std::sync::RwLock;
use tauri::Manager;

fn execute_graphql(
    schema: &graphql::GitqSchema,
    query: String,
    variables: Option<String>,
) -> Result<String, String> {
    let mut request = async_graphql::Request::new(query);
    if let Some(variables) = variables {
        let vars: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&variables)
            .map_err(|error| format!("GraphQL variables must be a JSON object: {error}"))?;
        request = request.variables(async_graphql::Variables::from_json(vars.into()));
    }
    let response = futures::executor::block_on(schema.execute(request));
    serde_json::to_string(&response)
        .map_err(|error| format!("Could not encode GraphQL response: {error}"))
}

#[tauri::command]
async fn graphql(
    query: String,
    variables: Option<String>,
    schema: tauri::State<'_, graphql::GitqSchema>,
) -> Result<String, String> {
    let schema = schema.inner().clone();
    tauri::async_runtime::spawn_blocking(move || execute_graphql(&schema, query, variables))
        .await
        .map_err(|error| format!("GraphQL request did not complete: {error}"))?
}

fn build_schema() -> graphql::GitqSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription)
        .data(AppState {
            repo_path: RwLock::new(None),
        })
        .finish()
}

fn main() {
    let schema = build_schema();

    tauri::Builder::default()
        .manage(schema)
        .invoke_handler(tauri::generate_handler![graphql])
        .setup(|app| {
            if cfg!(debug_assertions)
                && let Some(window) = app.get_webview_window("main")
            {
                window.open_devtools();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests;
