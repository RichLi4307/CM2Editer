//! v3 端到端集成测试：JSON v3.0 往返、`ProjectV3` 多文件工程管理（含无 `meta.json`）及 3 组落盘黄金快照

use CM2Editer::api::catalog::ApiCatalog;
use CM2Editer::code_gen::compile_module_with_symbols;
use CM2Editer::error::{FlowError, Result};
use CM2Editer::graph::v3::{GraphValidator, ProjectSymbolTable};
use CM2Editer::project::EDITOR_DIR;
use CM2Editer::project_v3::ProjectV3;
use CM2Editer::serializer::{GRAPH_VERSION_V3, GraphDocumentV3, ViewportV3};
use std::path::{Path, PathBuf};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&path);
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn golden_fixture_dir(suite: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("v3_golden")
        .join(suite)
}

fn load_v3_json_doc(suite: &str, stem: &str) -> Result<(GraphDocumentV3, String)> {
    let path = golden_fixture_dir(suite).join(format!("{stem}.v3.json"));
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| FlowError::Io(format!("read `{}`: {e}", path.display())))?;
    let doc = GraphDocumentV3::from_json(&raw)?;
    Ok((doc, raw))
}

fn load_golden_code(suite: &str, stem: &str) -> Result<String> {
    let path = golden_fixture_dir(suite).join(format!("{stem}.golden.code"));
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| FlowError::Io(format!("read `{}`: {e}", path.display())))?;
    Ok(raw.replace("\r\n", "\n"))
}

/// 验证 `GraphDocumentV3` 的 JSON 序列化 → 反序列化往返无损
fn assert_json_roundtrip_lossless(doc: &GraphDocumentV3) -> Result<()> {
    let pretty = doc.to_json_pretty()?;
    let decoded = GraphDocumentV3::from_json(&pretty)?;
    assert_eq!(decoded, *doc, "GraphDocumentV3 JSON roundtrip altered AST/graph");
    assert_eq!(decoded.version, GRAPH_VERSION_V3);
    Ok(())
}

/// 核查生成 `.code` 文本的词法与结构不变量（Tab 缩进、无 `//` 注释、无 `.Destroy()`、无 `_result = null`、无悬空 Listener、无 `[...]`/`{...}` 集合字面量）
fn assert_valid_code_syntax_invariants(code: &str) {
    assert!(!code.trim().is_empty(), "generated code should not be empty");
    for (idx, line) in code.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed_tabs = line.trim_start_matches('\t');
        assert!(
            !trimmed_tabs.starts_with(' '),
            "line {line_no} uses leading spaces instead of tabs: `{line}`"
        );
        assert!(
            !trimmed_tabs.starts_with("//"),
            "line {line_no} uses illegal `//` comment: `{line}`"
        );
        assert!(
            !line.contains(".Destroy("),
            "line {line_no} contains forbidden .Destroy(): `{line}`"
        );
        assert!(
            !line.contains("_result = null"),
            "line {line_no} contains redundant `_result = null`: `{line}`"
        );

        let is_listener_create = trimmed_tabs.contains("CreateListener(")
            || trimmed_tabs.contains("CreateListenerLocal(")
            || trimmed_tabs.contains("CreateEventListener(")
            || trimmed_tabs.contains("CreateEventListenerLocal(");
        if is_listener_create && !trimmed_tabs.starts_with('#') {
            assert!(
                trimmed_tabs.contains(" = ") || trimmed_tabs.starts_with("Local("),
                "line {line_no} contains dangling listener without handle binding: `{line}`"
            );
        }

        assert!(
            !trimmed_tabs.contains("= [")
                && !trimmed_tabs.contains("([")
                && !trimmed_tabs.contains("= {"),
            "line {line_no} contains illegal collection literal syntax: `{line}`"
        );
    }
}

#[test]
fn v3_json_document_roundtrip_and_version_rejection() -> Result<()> {
    let (base_doc, _) = load_v3_json_doc("snapshot1_test_mission", "main")?;
    let mut doc = GraphDocumentV3::with_meta_and_viewport(
        base_doc.module,
        serde_json::json!({ "title": { "en": "Test Mission" }, "schema_note": "passthrough" }),
        ViewportV3 {
            x: 120.5,
            y: -48.0,
            zoom: 1.25,
        },
    );
    doc.module.name = "main".to_string();

    assert_json_roundtrip_lossless(&doc)?;

    for bad_ver in ["1.0", "2.0", "0.9"] {
        let bad_json = serde_json::json!({
            "version": bad_ver,
            "module": doc.module
        })
        .to_string();
        assert!(matches!(
            GraphDocumentV3::from_json(&bad_json),
            Err(FlowError::VersionMismatch { .. })
        ));
    }

    let missing_ver = serde_json::json!({ "module": doc.module }).to_string();
    assert!(matches!(
        GraphDocumentV3::from_json(&missing_ver),
        Err(FlowError::VersionMismatch { .. })
    ));
    Ok(())
}

#[test]
fn v3_project_multi_file_optional_meta_and_export() -> Result<()> {
    let catalog = ApiCatalog::global();
    let guard = TempDirGuard::new("cm2_v3_project_e2e");

    // 1) 无 meta.json 的双文件工程加载、跨文件验证、编译、保存与导出
    let no_meta_root = guard.path.join("no_meta_mission");
    let editor_dir = no_meta_root.join(EDITOR_DIR);
    std::fs::create_dir_all(&editor_dir)
        .map_err(|e| FlowError::Io(format!("mkdir {}: {e}", editor_dir.display())))?;

    let (_, common_json) = load_v3_json_doc("snapshot1_test_mission", "common")?;
    let (_, main_json) = load_v3_json_doc("snapshot1_test_mission", "main")?;
    std::fs::write(editor_dir.join("common.code.json"), common_json)
        .map_err(|e| FlowError::Io(format!("write common.code.json: {e}")))?;
    std::fs::write(editor_dir.join("main.code.json"), main_json)
        .map_err(|e| FlowError::Io(format!("write main.code.json: {e}")))?;

    let mut project = ProjectV3::open(no_meta_root.clone(), catalog)?;
    assert!(
        project.meta.is_none(),
        "project without meta.json must keep meta as None"
    );
    assert_eq!(project.modules.len(), 2);

    let report = project.validate_all(catalog);
    assert!(
        report.is_ok(),
        "project validation failed: {:?}",
        report.errors()
    );

    project.compile_all(catalog)?;
    project.save(catalog)?;
    assert!(!no_meta_root.join("meta.json").exists());
    assert!(no_meta_root.join("common.code").exists());
    assert!(no_meta_root.join("main.code").exists());

    let export_dir = guard.path.join("exported_no_meta");
    project.export(&export_dir, catalog)?;
    let exported_project = export_dir.join("no_meta_mission");
    assert!(!exported_project.join(EDITOR_DIR).exists());
    assert!(!exported_project.join("meta.json").exists());
    assert!(exported_project.join("common.code").exists());
    assert!(exported_project.join("main.code").exists());

    // 2) 新建含 meta.json 的工程 + 额外未图化外部 .code 文件保护
    let mut created = ProjectV3::create(&guard.path, "full_project")?;
    let ext_path = created.root.join("external_handwritten.code");
    std::fs::write(&ext_path, "ext_helper:\n\tLog(\"untouched\")\n")
        .map_err(|e| FlowError::Io(format!("write external.code: {e}")))?;
    let reopened = ProjectV3::open(created.root.clone(), catalog)?;
    assert!(reopened.meta.is_some());
    let ext_file = reopened
        .get_module("external_handwritten")
        .ok_or_else(|| FlowError::NodeNotFound("external_handwritten".to_string()))?;
    assert!(ext_file.code_text_dirty);

    created.save(catalog)?;
    assert!(created.root.join("meta.json").exists());
    assert!(created.root.join("main.code").exists());
    Ok(())
}

#[test]
fn golden_snapshot_1_test_mission_dual_file() -> Result<()> {
    let catalog = ApiCatalog::global();
    let (doc_common, _) = load_v3_json_doc("snapshot1_test_mission", "common")?;
    let (doc_main, _) = load_v3_json_doc("snapshot1_test_mission", "main")?;

    assert_json_roundtrip_lossless(&doc_common)?;
    assert_json_roundtrip_lossless(&doc_main)?;

    let report = GraphValidator::validate_project(&[&doc_main.module, &doc_common.module], catalog);
    assert!(
        report.is_ok(),
        "snapshot 1 validation failed: {:?}",
        report.errors()
    );

    let (symbols, issues) =
        ProjectSymbolTable::from_modules(&[&doc_main.module, &doc_common.module]);
    assert!(issues.is_empty(), "symbol table issues: {:?}", issues);

    let compiled_common = compile_module_with_symbols(&doc_common.module, catalog, &symbols)?;
    let compiled_main = compile_module_with_symbols(&doc_main.module, catalog, &symbols)?;

    assert_valid_code_syntax_invariants(&compiled_common);
    assert_valid_code_syntax_invariants(&compiled_main);
    assert!(
        !compiled_common.contains("Local(\"thread\", _this)"),
        "common.code has no MissionFlow and must not emit Local(\"thread\", _this)"
    );

    let golden_common = load_golden_code("snapshot1_test_mission", "common")?;
    let golden_main = load_golden_code("snapshot1_test_mission", "main")?;
    assert_eq!(compiled_common, golden_common);
    assert_eq!(compiled_main, golden_main);
    Ok(())
}

#[test]
fn golden_snapshot_2_messenger_chat_buttons_gallery() -> Result<()> {
    let catalog = ApiCatalog::global();
    let (doc, _) = load_v3_json_doc("snapshot2_messenger", "main")?;
    assert_json_roundtrip_lossless(&doc)?;

    let (symbols, issues) = ProjectSymbolTable::from_modules(&[&doc.module]);
    assert!(issues.is_empty(), "symbol table issues: {:?}", issues);

    let report = GraphValidator::validate_module_with_symbols(&doc.module, catalog, &symbols);
    assert!(
        report.is_ok(),
        "snapshot 2 validation failed: {:?}",
        report.errors()
    );

    let compiled = compile_module_with_symbols(&doc.module, catalog, &symbols)?;
    assert_valid_code_syntax_invariants(&compiled);

    let golden = load_golden_code("snapshot2_messenger", "main")?;
    assert_eq!(compiled, golden);
    Ok(())
}

#[test]
fn golden_snapshot_3_multi_hud_state_queries_and_rawcode() -> Result<()> {
    let catalog = ApiCatalog::global();
    let (doc, _) = load_v3_json_doc("snapshot3_hud_state", "main")?;
    assert_json_roundtrip_lossless(&doc)?;

    let (symbols, issues) = ProjectSymbolTable::from_modules(&[&doc.module]);
    assert!(issues.is_empty(), "symbol table issues: {:?}", issues);

    let report = GraphValidator::validate_module_with_symbols(&doc.module, catalog, &symbols);
    assert!(
        report.is_ok(),
        "snapshot 3 validation failed: {:?}",
        report.errors()
    );

    let compiled = compile_module_with_symbols(&doc.module, catalog, &symbols)?;
    assert_valid_code_syntax_invariants(&compiled);

    let golden = load_golden_code("snapshot3_hud_state", "main")?;
    assert_eq!(compiled, golden);
    Ok(())
}
