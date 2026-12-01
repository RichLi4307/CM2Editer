//! v3 工程管理器（`ProjectV3`）：支持可选 `meta.json`、多 `.code` 文件、JSON v3.0 与跨文件符号表编译

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::api::catalog::ApiCatalog;
use crate::code_gen::{compile_module_with_symbols, lower_module_to_ast, CodeEmitter};
use crate::error::{FlowError, Result};
use crate::graph::v3::{
    GraphValidator, MissionModule, ProjectSymbolTable, ValidationIssue, ValidationReport,
};
use crate::project::{MissionMeta, DEFAULT_CODE_FILE, EDITOR_DIR};
use crate::serializer::{GraphDocumentV3, ViewportV3};

/// 工程内的单个 `.code` 模块及其 v3.0 持久化图文档
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeModuleFile {
    /// 不含 `.code` 扩展名的模块/文件基名（如 `"main"`、`"common"`）
    pub name: String,
    /// v3.0 节点图持久化文档
    pub document: GraphDocumentV3,
    /// 最近一次由节点图编译生成的 `.code` 文本
    #[serde(default)]
    pub generated_code: String,
    /// 当前代码文本内容（当 `code_text_dirty` 为真时保留手写/外部 `.code` 内容）
    #[serde(default)]
    pub code_text: String,
    /// 是否保留手动/外部 `.code` 文本而不被节点图自动覆盖
    #[serde(default)]
    pub code_text_dirty: bool,
}

impl CodeModuleFile {
    /// 创建一个空的 v3 模块文件对象
    pub fn new_empty(name: &str) -> Self {
        let module = MissionModule {
            id: format!("mod_{name}"),
            name: name.to_string(),
            ..MissionModule::default()
        };
        Self {
            name: name.to_string(),
            document: GraphDocumentV3::new(module),
            generated_code: String::new(),
            code_text: String::new(),
            code_text_dirty: false,
        }
    }

    /// 返回 `.code` 文件在工程根目录下的完整路径
    pub fn code_path(&self, root: &Path) -> PathBuf {
        root.join(format!("{}.code", self.name))
    }

    /// 返回 `.cm2editor/<name>.code.json` 的完整路径
    pub fn graph_path(&self, root: &Path) -> PathBuf {
        root.join(EDITOR_DIR)
            .join(format!("{}.code.json", self.name))
    }
}

/// v3 版 Custom Missions 2 工程文件夹管理器
///
/// 支持：
/// - 可选 `meta.json`（兼容无 `meta.json` 的外部 CM2 Mod 工程）；
/// - 多 `.code` 模块共享全局标签与顶层句柄符号表；
/// - `.cm2editor/*.code.json` 严格按 `version: "3.0"` 持久化。
#[derive(Debug, Clone)]
pub struct ProjectV3 {
    /// 工程根目录路径
    pub root: PathBuf,
    /// 可选 `meta.json`（缺失时为 `None`）
    pub meta: Option<MissionMeta>,
    /// 工程内所有 `.code` 模块文件
    pub modules: Vec<CodeModuleFile>,
    /// 当前激活模块名（不含扩展名）
    pub active_module: String,
}

impl ProjectV3 {
    /// 在 `parent/name` 下创建新 v3 工程，写入默认 `meta.json`、`main.code` 与 `.cm2editor/main.code.json`
    pub fn create(parent: &Path, name: &str) -> Result<Self> {
        let root = parent.join(name);
        std::fs::create_dir_all(&root)?;

        let main_mod = CodeModuleFile::new_empty(DEFAULT_CODE_FILE);
        let mut project = Self {
            root,
            meta: Some(MissionMeta::with_title(name)),
            modules: vec![main_mod],
            active_module: DEFAULT_CODE_FILE.to_string(),
        };
        project.save(ApiCatalog::global())?;
        Ok(project)
    }

    /// 打开已有 Custom Missions 2 工程文件夹
    ///
    /// - 若不存在 `meta.json`，`meta` 保持为 `None`（不报错，也不强制创建）；
    /// - 若某 `.code` 文件缺少 `.cm2editor/<name>.code.json`，则保留其原始 `.code` 文本并标记 `code_text_dirty = true`；
    /// - 若 `.code.json` 为旧版 `1.0`/`2.0` 或缺失 `version`，返回 [`FlowError::VersionMismatch`]。
    pub fn open(root: PathBuf, catalog: &ApiCatalog) -> Result<Self> {
        if !root.is_dir() {
            return Err(FlowError::Validation(format!(
                "Project path is not a directory: {}",
                root.display()
            )));
        }

        let meta_path = root.join("meta.json");
        let meta = if meta_path.is_file() {
            let raw = std::fs::read_to_string(&meta_path)?;
            Some(serde_json::from_str::<MissionMeta>(&raw).map_err(FlowError::from)?)
        } else {
            None
        };

        let stems = collect_module_stems(&root);
        let mut modules = Vec::new();
        for stem in stems {
            modules.push(load_module_file(&root, &stem)?);
        }
        if modules.is_empty() {
            modules.push(CodeModuleFile::new_empty(DEFAULT_CODE_FILE));
        }

        let active_module = modules
            .first()
            .map_or_else(|| DEFAULT_CODE_FILE.to_string(), |m| m.name.clone());

        let mut project = Self {
            root,
            meta,
            modules,
            active_module,
        };

        if project.validate_all(catalog).is_ok() {
            let (symbols, _) = project.build_symbol_table();
            for module in &mut project.modules {
                if !module.code_text_dirty {
                    let compiled =
                        compile_module_with_symbols(&module.document.module, catalog, &symbols)?;
                    module.generated_code = compiled.clone();
                    module.code_text = compiled;
                }
            }
        }

        Ok(project)
    }

    /// 汇总工程内所有模块，构建跨 `.code` 文件共享的顶层符号表
    pub fn build_symbol_table(&self) -> (ProjectSymbolTable, Vec<ValidationIssue>) {
        let refs: Vec<&MissionModule> = self
            .modules
            .iter()
            .map(|m| &m.document.module)
            .collect();
        ProjectSymbolTable::from_modules(&refs)
    }

    /// 跨所有 `.code` 模块执行完整工程校验
    pub fn validate_all(&self, catalog: &ApiCatalog) -> ValidationReport {
        let refs: Vec<&MissionModule> = self
            .modules
            .iter()
            .map(|m| &m.document.module)
            .collect();
        GraphValidator::validate_project(&refs, catalog)
    }

    /// 先执行工程级校验，再按跨文件符号表编译所有非手动编辑模块
    pub fn compile_all(&mut self, catalog: &ApiCatalog) -> Result<()> {
        let report = self.validate_all(catalog);
        if !report.is_ok() {
            return Err(format_report_errors(&report));
        }

        let (symbols, _) = self.build_symbol_table();
        for module in &mut self.modules {
            let compiled =
                compile_module_with_symbols(&module.document.module, catalog, &symbols)?;
            module.generated_code = compiled.clone();
            if !module.code_text_dirty {
                module.code_text = compiled;
            }
        }
        Ok(())
    }

    /// 校验、编译并保存整个工程（写入 `meta.json`（若存在）、各 `.code` 与 `.cm2editor/*.code.json`）
    pub fn save(&mut self, catalog: &ApiCatalog) -> Result<()> {
        self.compile_all(catalog)?;
        std::fs::create_dir_all(&self.root)?;

        if let Some(meta) = &self.meta {
            let meta_json = serde_json::to_string_pretty(meta).map_err(FlowError::from)?;
            std::fs::write(self.root.join("meta.json"), meta_json)?;
        }

        let editor_dir = self.root.join(EDITOR_DIR);
        std::fs::create_dir_all(&editor_dir)?;

        for module in &self.modules {
            let code_content = if module.code_text_dirty {
                &module.code_text
            } else {
                &module.generated_code
            };
            std::fs::write(module.code_path(&self.root), code_content)?;
            let doc_json = module.document.to_json_pretty()?;
            std::fs::write(module.graph_path(&self.root), doc_json)?;
        }

        Ok(())
    }

    /// 校验并导出纯净游戏模组包到 `destination/<project_name>/`
    ///
    /// 仅输出 `meta.json`（当 `meta` 为 `Some` 时）、`.code` 文件及非隐藏资源目录（如 `Images/`），
    /// 不复制 `.cm2editor/` 编辑器内部目录。
    pub fn export(&self, destination: &Path, catalog: &ApiCatalog) -> Result<()> {
        let report = self.validate_all(catalog);
        if !report.is_ok() {
            return Err(format_report_errors(&report));
        }

        let project_name = self
            .root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "UnknownProject".to_string());
        let target = destination.join(project_name);
        std::fs::create_dir_all(&target)?;

        if let Some(meta) = &self.meta {
            let meta_json = serde_json::to_string_pretty(meta).map_err(FlowError::from)?;
            std::fs::write(target.join("meta.json"), meta_json)?;
        }

        let (symbols, _) = self.build_symbol_table();
        for module in &self.modules {
            let content = if module.code_text_dirty {
                module.code_text.clone()
            } else {
                compile_module_with_symbols(&module.document.module, catalog, &symbols)?
            };
            std::fs::write(module.code_path(&target), content)?;
        }

        copy_asset_subdirs(&self.root, &target)?;
        Ok(())
    }

    /// 新增一个 `.code` 模块文件并设为当前激活模块
    pub fn add_module(&mut self, name: &str) -> Result<&mut CodeModuleFile> {
        let sanitized = sanitize_module_name(name);
        if sanitized.is_empty() {
            return Err(FlowError::Validation(
                "Module name cannot be empty".to_string(),
            ));
        }
        if self.modules.iter().any(|m| m.name == sanitized) {
            return Err(FlowError::Validation(format!(
                "Module `{sanitized}` already exists"
            )));
        }

        self.modules.push(CodeModuleFile::new_empty(&sanitized));
        self.modules.sort_by(|a, b| a.name.cmp(&b.name));
        self.active_module = sanitized.clone();
        self.modules
            .iter_mut()
            .find(|m| m.name == sanitized)
            .ok_or(FlowError::NodeNotFound(sanitized))
    }

    /// 按模块基名获取只读引用
    pub fn get_module(&self, name: &str) -> Option<&CodeModuleFile> {
        self.modules.iter().find(|m| m.name == name)
    }

    /// 按模块基名获取可变引用
    pub fn get_module_mut(&mut self, name: &str) -> Option<&mut CodeModuleFile> {
        self.modules.iter_mut().find(|m| m.name == name)
    }

    /// 移除指定 `.code` 模块及其磁盘文件
    pub fn remove_module(&mut self, name: &str) -> Result<()> {
        let Some(pos) = self.modules.iter().position(|m| m.name == name) else {
            return Err(FlowError::Validation(format!(
                "Module `{name}` does not exist"
            )));
        };
        let removed = self.modules.remove(pos);

        let code_path = removed.code_path(&self.root);
        if code_path.is_file() {
            std::fs::remove_file(code_path)?;
        }
        let graph_path = removed.graph_path(&self.root);
        if graph_path.is_file() {
            std::fs::remove_file(graph_path)?;
        }

        if self.active_module == name {
            self.active_module = self
                .modules
                .first()
                .map(|m| m.name.clone())
                .unwrap_or_default();
        }
        Ok(())
    }

    /// 切换当前激活模块
    pub fn set_active_module(&mut self, name: &str) -> Result<()> {
        if self.modules.iter().any(|m| m.name == name) {
            self.active_module = name.to_string();
            Ok(())
        } else {
            Err(FlowError::Validation(format!(
                "Module `{name}` does not exist in project"
            )))
        }
    }

    /// 获取当前激活模块只读引用
    pub fn active_module_file(&self) -> Option<&CodeModuleFile> {
        self.get_module(&self.active_module)
    }

    /// 获取当前激活模块可变引用
    pub fn active_module_file_mut(&mut self) -> Option<&mut CodeModuleFile> {
        let active = self.active_module.clone();
        self.get_module_mut(&active)
    }

    /// 使用新图模型和视口更新指定模块，并重新生成其预览 `.code` 文本
    pub fn update_module_graph(
        &mut self,
        name: &str,
        module: MissionModule,
        viewport: ViewportV3,
        catalog: &ApiCatalog,
    ) -> Result<()> {
        let Some(file) = self.get_module_mut(name) else {
            return Err(FlowError::Validation(format!(
                "Module `{name}` does not exist in project"
            )));
        };
        file.document.module = module;
        file.document.viewport = viewport;
        let ast = lower_module_to_ast(&file.document.module, catalog)?;
        let code = CodeEmitter::emit(&ast);
        file.generated_code = code.clone();
        file.code_text = code;
        file.code_text_dirty = false;
        Ok(())
    }
}

fn format_report_errors(report: &ValidationReport) -> FlowError {
    let joined = report
        .errors()
        .iter()
        .map(|i| format!("[{}] {}", i.code, i.message))
        .collect::<Vec<_>>()
        .join("; ");
    FlowError::Validation(joined)
}

fn collect_module_stems(root: &Path) -> Vec<String> {
    let mut stems = BTreeSet::new();

    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("code"))
                && let Some(stem) = path.file_stem()
            {
                stems.insert(stem.to_string_lossy().to_string());
            }
        }
    }

    let editor_dir = root.join(EDITOR_DIR);
    if let Ok(entries) = std::fs::read_dir(editor_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && let Some(file_name) = path.file_name().and_then(|n| n.to_str())
            {
                let lower = file_name.to_ascii_lowercase();
                if lower.ends_with(".code.json") {
                    let stem = &file_name[..file_name.len() - ".code.json".len()];
                    if !stem.is_empty() {
                        stems.insert(stem.to_string());
                    }
                }
            }
        }
    }

    stems.into_iter().collect()
}

fn load_module_file(root: &Path, stem: &str) -> Result<CodeModuleFile> {
    let code_path = root.join(format!("{stem}.code"));
    let graph_path = root.join(EDITOR_DIR).join(format!("{stem}.code.json"));

    let code_text = if code_path.is_file() {
        std::fs::read_to_string(&code_path)?
    } else {
        String::new()
    };

    if graph_path.is_file() {
        let json = std::fs::read_to_string(&graph_path)?;
        let document = GraphDocumentV3::from_json(&json)?;
        Ok(CodeModuleFile {
            name: stem.to_string(),
            document,
            generated_code: String::new(),
            code_text,
            code_text_dirty: false,
        })
    } else {
        let mut module = CodeModuleFile::new_empty(stem);
        module.code_text = code_text;
        module.code_text_dirty = true;
        Ok(module)
    }
}

fn copy_asset_subdirs(root: &Path, target: &Path) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if name == EDITOR_DIR || name.starts_with('.') {
            continue;
        }
        copy_dir_recursive(&path, &target.join(name))?;
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)?.flatten() {
        let path = entry.path();
        let file_name = path
            .file_name()
            .ok_or_else(|| FlowError::Io(format!("Cannot get file name: {}", path.display())))?;
        let target = dst.join(file_name);
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn sanitize_module_name(name: &str) -> String {
    let mut trimmed = name.trim().to_string();
    if trimmed.to_ascii_lowercase().ends_with(".code") {
        let new_len = trimmed.len() - 5;
        trimmed.truncate(new_len);
    }
    trimmed
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == ' ' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::v3::{BlockGraph, FunctionBlock, ListenerBlock, Node, NodeKind, ParamValue, SpawnListenerKind};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4()));
            let _ = std::fs::create_dir_all(&dir);
            Self { path: dir }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn test_project_v3_create_save_open_with_cross_file_references() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_v3_proj");

        let Ok(mut proj) = ProjectV3::create(&temp.path, "MyMission") else {
            panic!("ProjectV3::create failed");
        };
        let Ok(common) = proj.add_module("common") else {
            panic!("add_module(common) failed");
        };
        common.document.module.listeners.push(ListenerBlock {
            id: "lst_tick".to_string(),
            name: "common_tick".to_string(),
            kind: SpawnListenerKind::Listener,
            event_name: None,
            auto_spawn: false,
            var_name: None,
            params: vec![],
            body: BlockGraph::new(),
        });

        let mut main_init = BlockGraph::new();
        let mut sp = Node::new(
            "sp1",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::Listener,
                target_label: Some("common_tick".to_string()),
                event_name: None,
            },
        );
        sp.result_var = Some("tick_handle".to_string());
        let _ = main_init.add_node(sp);

        if let Some(main_mod) = proj.get_module_mut("main") {
            main_mod.document.module.init = main_init;
        } else {
            panic!("missing main module");
        }

        if let Err(e) = proj.save(catalog) {
            panic!("save failed: {e}");
        }

        let Ok(reopened) = ProjectV3::open(temp.path.join("MyMission"), catalog) else {
            panic!("open failed");
        };
        assert!(reopened.meta.is_some());
        assert_eq!(reopened.modules.len(), 2);
        let Some(main_file) = reopened.get_module("main") else {
            panic!("missing main after reopen");
        };
        assert_eq!(
            main_file.generated_code,
            "tick_handle = CreateListener(\"common_tick\")\n"
        );
    }

    #[test]
    fn test_project_v3_open_and_export_without_meta_json_preserves_external_code() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_v3_nometa");
        let proj_dir = temp.path.join("ExternalMod");
        let img_dir = proj_dir.join("Images");
        if std::fs::create_dir_all(&img_dir).is_err() {
            panic!("failed to create test dir");
        }
        let raw_code = "helper:\n\tLog(\"external\")\n";
        if std::fs::write(proj_dir.join("helper.code"), raw_code).is_err() {
            panic!("failed to write external .code");
        }
        if std::fs::write(img_dir.join("pic.txt"), "img").is_err() {
            panic!("failed to write image asset");
        }

        let Ok(opened) = ProjectV3::open(proj_dir.clone(), catalog) else {
            panic!("open external mod failed");
        };
        assert!(opened.meta.is_none());
        let Some(helper) = opened.get_module("helper") else {
            panic!("missing helper module");
        };
        assert!(helper.code_text_dirty);
        assert_eq!(helper.code_text, raw_code);

        let export_root = temp.path.join("Exported");
        if let Err(e) = opened.export(&export_root, catalog) {
            panic!("export failed: {e}");
        }
        let exported_dir = export_root.join("ExternalMod");
        assert!(!exported_dir.join("meta.json").exists());
        assert!(!exported_dir.join(EDITOR_DIR).exists());
        assert_eq!(
            std::fs::read_to_string(exported_dir.join("helper.code")).ok(),
            Some(raw_code.to_string())
        );
        assert!(exported_dir.join("Images").join("pic.txt").is_file());
    }

    #[test]
    fn test_project_v3_open_rejects_legacy_v2_json_and_save_blocks_cross_file_collisions() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_v3_legacy");
        let proj_dir = temp.path.join("LegacyMod");
        let editor_dir = proj_dir.join(EDITOR_DIR);
        if std::fs::create_dir_all(&editor_dir).is_err() {
            panic!("failed to create legacy dir");
        }
        if std::fs::write(proj_dir.join("main.code"), "main:\n").is_err() {
            panic!("failed to write main.code");
        }
        if std::fs::write(
            editor_dir.join("main.code.json"),
            r#"{"version":"2.0","graph":{}}"#,
        )
        .is_err()
        {
            panic!("failed to write legacy json");
        }

        match ProjectV3::open(proj_dir, catalog) {
            Err(FlowError::VersionMismatch { file, supported }) => {
                assert_eq!(file, "2.0");
                assert_eq!(supported, "3.0");
            }
            other => panic!("expected VersionMismatch, got: {other:?}"),
        }

        // 跨文件句柄/标签冲突阻止 save 与 export
        let Ok(mut proj) = ProjectV3::create(&temp.path, "ConflictProj") else {
            panic!("create failed");
        };
        let _ = proj.add_module("side");
        for mod_name in ["main", "side"] {
            if let Some(m) = proj.get_module_mut(mod_name) {
                m.document.module.functions.push(FunctionBlock {
                    id: format!("fn_{mod_name}"),
                    name: "shared_dup".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                });
                let mut g = BlockGraph::new();
                let mut log = Node::new(
                    "l1",
                    NodeKind::ApiCall {
                        api_id: "log".to_string(),
                    },
                );
                log.params
                    .insert("output".to_string(), ParamValue::string("hi"));
                let _ = g.add_node(log);
                m.document.module.init = g;
            }
        }
        assert!(proj.save(catalog).is_err());
        assert!(proj.export(&temp.path.join("Out"), catalog).is_err());
    }
}
