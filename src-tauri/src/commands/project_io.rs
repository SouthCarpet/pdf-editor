// Phase 15 Task 80 — Project import / export.
//
// Serializes a Project plus its files and attached pipeline presets to a
// portable `.pdf-project` JSON file. project_import is the inverse and is
// implemented as "create new project from the snapshot" — IDs are not
// preserved (the import allocates fresh ones) so the same file can be
// imported twice without collisions.
//
// File format: pretty-printed JSON, schema below. Forward-compatible: new
// fields use #[serde(default)] so older files still parse. The .pdf-project
// extension is a convention; the parser accepts any JSON file conforming to
// the ProjectExport shape.
use crate::app_state::AppState;
use crate::error::{run_blocking, AppError, AppResult};
use crate::persistence::pipeline_presets::{
    create_preset, get_preset, NewPipelinePreset, PipelinePreset,
};
use crate::persistence::projects::{
    add_project_file, add_project_pipeline, create_project, get_project, list_project_files,
    list_project_pipelines, NewProject, Project,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct ProjectExport {
    pub project: Project,
    pub files: Vec<String>,
    pub pipelines: Vec<PipelinePreset>,
}

#[tauri::command]
#[specta::specta]
pub async fn project_export(
    state: State<'_, AppState>,
    id: i64,
    output_path: String,
) -> AppResult<()> {
    let export = read_export(&state.pool, id).await?;
    let bytes = serde_json::to_vec_pretty(&export).map_err(|e| AppError::Internal {
        detail: e.to_string(),
    })?;
    // Plan 177 A1 fix round 1: the export replaces the user's file atomically.
    let target = std::path::PathBuf::from(&output_path);
    run_blocking(move || Ok(crate::util::atomic_write::write_replace(&target, &bytes)?)).await
}

/// The project `id` with its files and its pipeline presets.
async fn read_export(pool: &SqlitePool, id: i64) -> AppResult<ProjectExport> {
    let project = get_project(pool, id)
        .await?
        .ok_or_else(|| AppError::InvalidArgument {
            detail: "no such project".into(),
        })?;
    let files = list_project_files(pool, id).await?;
    let mut pipelines = Vec::new();
    for pid in list_project_pipelines(pool, id).await? {
        if let Some(p) = get_preset(pool, pid).await? {
            pipelines.push(p);
        }
    }
    Ok(ProjectExport {
        project,
        files,
        pipelines,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn project_import(state: State<'_, AppState>, input_path: String) -> AppResult<i64> {
    let bytes = tokio::fs::read(&input_path).await?;
    let exp: ProjectExport =
        serde_json::from_slice(&bytes).map_err(|e| AppError::InvalidArgument {
            detail: e.to_string(),
        })?;
    let new_id = create_project(
        &state.pool,
        &NewProject {
            name: exp.project.name.clone(),
            description: exp.project.description.clone(),
        },
    )
    .await?;
    for f in exp.files {
        add_project_file(&state.pool, new_id, &f).await?;
    }
    for pre in exp.pipelines {
        let pid = create_preset(
            &state.pool,
            &NewPipelinePreset {
                name: pre.name.clone(),
                description: pre.description.clone(),
                graph_json: pre.graph_json.clone(),
            },
        )
        .await?;
        add_project_pipeline(&state.pool, new_id, pid).await?;
    }
    Ok(new_id)
}
