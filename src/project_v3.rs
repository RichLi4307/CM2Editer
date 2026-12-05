//! v3 工程管理器（`ProjectV3`）：支持可选 `meta.json`、多 `.code` 文件、JSON v3.0 与跨文件符号表编译

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::api::catalog::ApiCatalog;
use crate::code_gen::{CodeEmitter, compile_module_with_symbols, lower_module_to_ast_with_symbols};
use crate::error::{FlowError, Result};
use crate::graph::v3::{
    GraphValidator, MissionModule, ProjectSymbolTable, ValidationIssue, ValidationReport,
};
use crate::project::{DEFAULT_CODE_FILE, EDITOR_DIR};
use crate::serializer::{GraphDocumentV3, ViewportV3};

/// 官方 `meta.json` 多形态本地化文本：普通字符串或多语言键值映射
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocalizedText {
    /// 单一纯文本（官方所有语言通用）
    Plain(String),
    /// 按语言代码映射的文本（如 `{"En": "...", "Ja": "..."}`）
    ByLang(BTreeMap<String, String>),
}

/// v3 版 `meta.json` 设置菜单项（兼容 `title`/`Enum.options` 双形态及未知扩展字段）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "PascalCase")]
pub enum SettingV3 {
    /// 纯文本说明标签
    Label {
        /// 显示文本
        title: LocalizedText,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
    /// 整数滑块
    Integer {
        /// `_settings.<name>` 键名
        name: String,
        /// 显示名称
        title: LocalizedText,
        /// 最小值
        #[serde(default, skip_serializing_if = "Option::is_none")]
        minvalue: Option<i64>,
        /// 最大值
        #[serde(default, skip_serializing_if = "Option::is_none")]
        maxvalue: Option<i64>,
        /// 默认值
        #[serde(default)]
        default: i64,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
    /// 浮点滑块
    Float {
        /// `_settings.<name>` 键名
        name: String,
        /// 显示名称
        title: LocalizedText,
        /// 最小值
        #[serde(default, skip_serializing_if = "Option::is_none")]
        minvalue: Option<f64>,
        /// 最大值
        #[serde(default, skip_serializing_if = "Option::is_none")]
        maxvalue: Option<f64>,
        /// 默认值
        #[serde(default)]
        default: f64,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
    /// 布尔开关
    Boolean {
        /// `_settings.<name>` 键名
        name: String,
        /// 显示名称
        title: LocalizedText,
        /// 默认值
        #[serde(default)]
        default: bool,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
    /// 文本输入框
    String {
        /// `_settings.<name>` 键名
        name: String,
        /// 显示名称
        title: LocalizedText,
        /// 默认值
        #[serde(default)]
        default: String,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
    /// 枚举选项框
    Enum {
        /// `_settings.<name>` 键名
        name: String,
        /// 显示名称
        title: LocalizedText,
        /// 选项显示列表（支持每项单字符串或多语言对象）
        #[serde(default)]
        options: Vec<LocalizedText>,
        /// 默认索引（0 基）
        #[serde(default)]
        default: usize,
        /// 未知扩展字段透传
        #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
        extra: BTreeMap<String, serde_json::Value>,
    },
}

/// v3 版官方 `meta.json` 数据模型（完全对齐 `docs/documentation.html` 双形态规范）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MissionMetaV3 {
    /// 任务标题（可选：单字符串或语言映射）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<LocalizedText>,
    /// 任务描述（可选：单字符串或语言映射）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<LocalizedText>,
    /// 任务是否默认启用（可选）
    #[serde(
        default,
        rename = "defaultactive",
        skip_serializing_if = "Option::is_none"
    )]
    pub default_active: Option<bool>,
    /// 设置菜单项列表
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingV3>,
    /// 未知扩展字段无损透传
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl MissionMetaV3 {
    /// 创建带默认英文标题的 v3 `meta.json` 模型
    pub fn with_title(title: &str) -> Self {
        let mut map = BTreeMap::new();
        map.insert("En".to_string(), title.to_string());
        Self {
            title: Some(LocalizedText::ByLang(map)),
            description: None,
            default_active: Some(false),
            settings: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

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
    pub meta: Option<MissionMetaV3>,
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
            meta: Some(MissionMetaV3::with_title(name)),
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
    /// - 若磁盘 `.code` 内容与节点图编译产出不一致，保留磁盘 `.code` 原文并自动标记 `code_text_dirty = true`；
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
            Some(serde_json::from_str::<MissionMetaV3>(&raw).map_err(FlowError::from)?)
        } else {
            None
        };

        let stems = collect_module_stems(&root);
        let mut modules = Vec::new();
        let mut disk_code_flags = Vec::new();
        for stem in stems {
            let (module_file, disk_code_exists) = load_module_file(&root, &stem)?;
            modules.push(module_file);
            disk_code_flags.push(disk_code_exists);
        }
        if modules.is_empty() {
            modules.push(CodeModuleFile::new_empty(DEFAULT_CODE_FILE));
            disk_code_flags.push(false);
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

        let (symbols, _) = project.build_symbol_table();
        for (module, disk_code_exists) in project.modules.iter_mut().zip(disk_code_flags) {
            if !module.code_text_dirty
                && GraphValidator::validate_module_with_symbols(
                    &module.document.module,
                    catalog,
                    &symbols,
                )
                .is_ok()
                && let Ok(compiled) =
                    compile_module_with_symbols(&module.document.module, catalog, &symbols)
            {
                module.generated_code = compiled.clone();
                if disk_code_exists
                    && normalize_newlines(&module.code_text) != normalize_newlines(&compiled)
                {
                    // 外部编辑器曾改写磁盘 .code：保留磁盘原文，禁止静默覆盖
                    module.code_text_dirty = true;
                } else {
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

    /// 校验、编译并保存整个工程（写入 `meta.json`（若存在）、各 `.code` 与非脏模块的 `.cm2editor/*.code.json`）
    pub fn save(&mut self, catalog: &ApiCatalog) -> Result<()> {
        self.compile_all(catalog)?;
        std::fs::create_dir_all(&self.root)?;

        if let Some(meta) = &self.meta {
            let meta_json = serde_json::to_string_pretty(meta).map_err(FlowError::from)?;
            std::fs::write(self.root.join("meta.json"), meta_json)?;
        }

        let editor_dir = self.root.join(EDITOR_DIR);
        let mut editor_dir_ready = false;

        for module in &self.modules {
            let code_content = if module.code_text_dirty {
                &module.code_text
            } else {
                &module.generated_code
            };
            std::fs::write(module.code_path(&self.root), code_content)?;
            // 纯手写/外部修改的 .code 模块禁止落盘空或旧的 .code.json，以免下次打开重置 dirty 状态
            if !module.code_text_dirty {
                if !editor_dir_ready {
                    std::fs::create_dir_all(&editor_dir)?;
                    editor_dir_ready = true;
                }
                let doc_json = module.document.to_json_pretty()?;
                std::fs::write(module.graph_path(&self.root), doc_json)?;
            }
        }

        Ok(())
    }

    /// 校验并导出纯净游戏模组包到 `destination/<project_name>/`
    ///
    /// 仅输出 `meta.json`（当 `meta` 为 `Some` 时）、`.code` 文件及非隐藏资源目录（如 `Images/`），
    /// 不复制 `.cm2editor/` 编辑器内部目录，并拦截位于工程根目录内部的自嵌套导出路径。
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

        let norm_root = normalize_path_for_prefix_check(&self.root)?;
        let norm_dest = normalize_path_for_prefix_check(destination)?;
        let norm_target = normalize_path_for_prefix_check(&target)?;
        if is_same_or_descendant(&norm_dest, &norm_root)
            || is_same_or_descendant(&norm_target, &norm_root)
        {
            return Err(FlowError::Validation(format!(
                "Export destination `{}` cannot be the project directory or inside `{}`",
                destination.display(),
                self.root.display()
            )));
        }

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

    /// 新增一个 `.code` 模块文件并设为当前激活模块（按 ASCII 大小写不敏感判重）
    pub fn add_module(&mut self, name: &str) -> Result<&mut CodeModuleFile> {
        let sanitized = sanitize_module_name(name);
        if sanitized.is_empty() {
            return Err(FlowError::Validation(
                "Module name cannot be empty".to_string(),
            ));
        }
        if self
            .modules
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(&sanitized))
        {
            return Err(FlowError::Validation(format!(
                "Module `{sanitized}` already exists"
            )));
        }

        self.modules.push(CodeModuleFile::new_empty(&sanitized));
        self.modules.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then_with(|| a.name.cmp(&b.name))
        });
        self.active_module = sanitized.clone();
        self.modules
            .iter_mut()
            .find(|m| m.name.eq_ignore_ascii_case(&sanitized))
            .ok_or(FlowError::NodeNotFound(sanitized))
    }

    /// 按模块基名获取只读引用（大小写不敏感匹配）
    pub fn get_module(&self, name: &str) -> Option<&CodeModuleFile> {
        self.modules
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
    }

    /// 按模块基名获取可变引用（大小写不敏感匹配）
    pub fn get_module_mut(&mut self, name: &str) -> Option<&mut CodeModuleFile> {
        self.modules
            .iter_mut()
            .find(|m| m.name.eq_ignore_ascii_case(name))
    }

    /// 移除指定 `.code` 模块及其磁盘文件
    pub fn remove_module(&mut self, name: &str) -> Result<()> {
        let Some(pos) = self
            .modules
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name))
        else {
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

        if self.active_module.eq_ignore_ascii_case(&removed.name) {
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
        if let Some(found) = self
            .modules
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
        {
            self.active_module = found.name.clone();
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

    /// 使用新图模型和视口事务式更新指定模块：仅当工程符号表校验与编译全部成功后才提交
    pub fn update_module_graph(
        &mut self,
        name: &str,
        module: MissionModule,
        viewport: ViewportV3,
        catalog: &ApiCatalog,
    ) -> Result<()> {
        let Some(idx) = self
            .modules
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name))
        else {
            return Err(FlowError::Validation(format!(
                "Module `{name}` does not exist in project"
            )));
        };

        let mut candidate_refs: Vec<&MissionModule> = self
            .modules
            .iter()
            .enumerate()
            .filter_map(|(i, m)| (i != idx).then_some(&m.document.module))
            .collect();
        // 当前编辑模块必须置于末尾，确保与排在更前的模块重名时由自己认领冲突错误
        candidate_refs.push(&module);
        let (symbols, sym_issues) = ProjectSymbolTable::from_modules(&candidate_refs);
        let mut report = GraphValidator::validate_module_with_symbols(&module, catalog, &symbols);
        for issue in sym_issues {
            if issue.module_id.as_deref() == Some(module.id.as_str()) {
                report.issues.push(issue);
            }
        }
        if !report.is_ok() {
            return Err(format_report_errors(&report));
        }

        let ast = lower_module_to_ast_with_symbols(&module, catalog, &symbols)?;
        let compiled = CodeEmitter::emit(&ast);

        let file = &mut self.modules[idx];
        file.document.module = module;
        file.document.viewport = viewport;
        file.generated_code = compiled.clone();
        file.code_text = compiled;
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

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

fn normalize_path_for_prefix_check(path: &Path) -> Result<PathBuf> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };

    // 先词法折叠 `.` / `..`，避免 `nonexistent/../..` 阻塞回溯已有父目录
    let mut folded = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(
                    folded.components().next_back(),
                    None | Some(Component::Prefix(_) | Component::RootDir)
                ) {
                    folded.pop();
                }
            }
            other => folded.push(other),
        }
    }

    let mut existing = folded;
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else {
            break;
        };
        tail.push(name);
        if !existing.pop() {
            break;
        }
    }

    let mut base = if existing.exists() {
        std::fs::canonicalize(&existing)?
    } else {
        existing
    };

    for comp in tail.into_iter().rev() {
        base.push(comp);
    }
    Ok(base)
}

fn component_eq_fs(a: &Component<'_>, b: &Component<'_>) -> bool {
    #[cfg(windows)]
    {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn is_same_or_descendant(candidate: &Path, base: &Path) -> bool {
    let cand_comps: Vec<Component<'_>> = candidate.components().collect();
    let base_comps: Vec<Component<'_>> = base.components().collect();
    if cand_comps.len() < base_comps.len() {
        return false;
    }
    cand_comps
        .iter()
        .zip(base_comps.iter())
        .all(|(c, b)| component_eq_fs(c, b))
}

fn collect_module_stems(root: &Path) -> Vec<String> {
    let mut stems: BTreeMap<String, String> = BTreeMap::new();

    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("code"))
                && let Some(stem) = path.file_stem()
            {
                let s = stem.to_string_lossy().to_string();
                stems.entry(s.to_ascii_lowercase()).or_insert(s);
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
                        stems
                            .entry(stem.to_ascii_lowercase())
                            .or_insert_with(|| stem.to_string());
                    }
                }
            }
        }
    }

    stems.into_values().collect()
}

fn find_graph_path_case_insensitive(root: &Path, stem: &str) -> Option<PathBuf> {
    let exact = root.join(EDITOR_DIR).join(format!("{stem}.code.json"));
    if exact.is_file() {
        return Some(exact);
    }
    let target_lower = format!("{}.code.json", stem.to_ascii_lowercase());
    let entries = std::fs::read_dir(root.join(EDITOR_DIR)).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.to_ascii_lowercase() == target_lower
        {
            return Some(path);
        }
    }
    None
}

fn load_module_file(root: &Path, stem: &str) -> Result<(CodeModuleFile, bool)> {
    let code_path = root.join(format!("{stem}.code"));
    let disk_code_exists = code_path.is_file();

    let code_text = if disk_code_exists {
        std::fs::read_to_string(&code_path)?
    } else {
        String::new()
    };

    if let Some(graph_path) = find_graph_path_case_insensitive(root, stem) {
        let json = std::fs::read_to_string(&graph_path)?;
        let document = GraphDocumentV3::from_json(&json)?;
        Ok((
            CodeModuleFile {
                name: stem.to_string(),
                document,
                generated_code: String::new(),
                code_text,
                code_text_dirty: false,
            },
            disk_code_exists,
        ))
    } else {
        let mut module = CodeModuleFile::new_empty(stem);
        module.code_text = code_text;
        module.code_text_dirty = true;
        Ok((module, disk_code_exists))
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

    #[test]
    fn test_p0_1_dirty_external_code_survives_open_save_open_export_roundtrips() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p0_1_dirty");
        let proj_dir = temp.path.join("ExtMod");
        if std::fs::create_dir_all(&proj_dir).is_err() {
            panic!("mkdir failed");
        }
        let precious = "helper:\n\tLog(\"precious\")\n";
        if std::fs::write(proj_dir.join("helper.code"), precious).is_err() {
            panic!("write helper.code failed");
        }

        // 1) open(external) -> save -> open -> save -> export 绝不写空 .code.json 或清空原文
        let Ok(mut p1) = ProjectV3::open(proj_dir.clone(), catalog) else {
            panic!("first open failed");
        };
        assert!(p1.get_module("helper").is_some_and(|m| m.code_text_dirty));
        if let Err(e) = p1.save(catalog) {
            panic!("first save failed: {e}");
        }
        assert!(!proj_dir.join(EDITOR_DIR).join("helper.code.json").exists());

        let Ok(mut p2) = ProjectV3::open(proj_dir.clone(), catalog) else {
            panic!("second open failed");
        };
        let Some(helper2) = p2.get_module("helper") else {
            panic!("missing helper after reopen");
        };
        assert!(helper2.code_text_dirty);
        assert_eq!(helper2.code_text, precious);
        if let Err(e) = p2.save(catalog) {
            panic!("second save failed: {e}");
        }

        let export_root = temp.path.join("ExportExt");
        if let Err(e) = p2.export(&export_root, catalog) {
            panic!("export failed: {e}");
        }
        assert_eq!(
            std::fs::read_to_string(proj_dir.join("helper.code")).ok(),
            Some(precious.to_string())
        );
        assert_eq!(
            std::fs::read_to_string(export_root.join("ExtMod").join("helper.code")).ok(),
            Some(precious.to_string())
        );

        // 2) 图化保存后在外部编辑器修改 .code -> 重新打开应保留外部修改并置 dirty=true
        let Ok(mut gproj) = ProjectV3::create(&temp.path, "EditedExt") else {
            panic!("create EditedExt failed");
        };
        let mut g_init = BlockGraph::new();
        let mut g_log = Node::new(
            "l1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        g_log
            .params
            .insert("output".to_string(), ParamValue::string("from_graph"));
        let _ = g_init.add_node(g_log);
        let mut graph_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            ..MissionModule::default()
        };
        graph_mod.init = g_init;
        if let Err(e) = gproj.update_module_graph("main", graph_mod, ViewportV3::default(), catalog)
        {
            panic!("update_module_graph failed: {e}");
        }
        if let Err(e) = gproj.save(catalog) {
            panic!("save graph failed: {e}");
        }

        let hand_edited = "Log(\"hand_edited\")\n";
        if std::fs::write(gproj.root.join("main.code"), hand_edited).is_err() {
            panic!("overwrite main.code externally failed");
        }
        let Ok(mut reopened_ext) = ProjectV3::open(gproj.root.clone(), catalog) else {
            panic!("reopen externally edited failed");
        };
        let Some(main_ext) = reopened_ext.get_module("main") else {
            panic!("missing main");
        };
        assert!(main_ext.code_text_dirty);
        assert_eq!(main_ext.code_text, hand_edited);
        if let Err(e) = reopened_ext.save(catalog) {
            panic!("save externally edited failed: {e}");
        }
        assert_eq!(
            std::fs::read_to_string(gproj.root.join("main.code")).ok(),
            Some(hand_edited.to_string())
        );
    }

    #[test]
    fn test_p1_1_update_module_graph_validates_and_is_atomic_on_error() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p1_1_atomic");
        let Ok(mut proj) = ProjectV3::create(&temp.path, "AtomicProj") else {
            panic!("create failed");
        };

        let mut good_init = BlockGraph::new();
        let mut good_log = Node::new(
            "g1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        good_log
            .params
            .insert("output".to_string(), ParamValue::string("good"));
        let _ = good_init.add_node(good_log);
        let good_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            init: good_init,
            ..MissionModule::default()
        };
        let good_vp = ViewportV3 {
            x: 10.0,
            y: 20.0,
            zoom: 1.0,
        };
        if let Err(e) = proj.update_module_graph("main", good_mod.clone(), good_vp.clone(), catalog)
        {
            panic!("good update failed: {e}");
        }

        // 场景 A：非法 .Destroy() 方法调用必须被拒绝，且保留原 code_text
        let mut destroy_init = BlockGraph::new();
        let mut bad_m = Node::new(
            "bm",
            NodeKind::MethodCall {
                object_type: Some("Zone".to_string()),
                method: "Destroy".to_string(),
            },
        );
        bad_m
            .params
            .insert("target".to_string(), ParamValue::expr("zone"));
        let _ = destroy_init.add_node(bad_m);
        let destroy_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            init: destroy_init,
            ..MissionModule::default()
        };
        assert!(
            proj.update_module_graph("main", destroy_mod, ViewportV3::default(), catalog)
                .is_err()
        );
        let Some(after_a) = proj.get_module("main") else {
            panic!("missing main");
        };
        assert_eq!(after_a.code_text, "Log(\"good\")\n");
        assert!(!after_a.code_text_dirty);

        // 场景 B：未知 api_id 返回 Err，且原有 document.module 与 viewport 均未被半更新篡改
        let mut unknown_init = BlockGraph::new();
        let _ = unknown_init.add_node(Node::new(
            "u1",
            NodeKind::ApiCall {
                api_id: "unknown_id".to_string(),
            },
        ));
        let unknown_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            init: unknown_init,
            ..MissionModule::default()
        };
        let bad_vp = ViewportV3 {
            x: 88.0,
            y: 0.0,
            zoom: 1.5,
        };
        assert!(
            proj.update_module_graph("main", unknown_mod, bad_vp, catalog)
                .is_err()
        );
        let Some(after_b) = proj.get_module("main") else {
            panic!("missing main");
        };
        assert_eq!(after_b.document.module, good_mod);
        assert_eq!(after_b.document.viewport, good_vp);
        assert_eq!(after_b.code_text, "Log(\"good\")\n");
    }

    #[test]
    fn test_p1_2_mission_meta_v3_dual_text_and_official_examples() {
        // 1) 审计报告复现 JSON：普通字符串 title/description + 多语言 Boolean.title + 多语言 Enum.options + 未知字段
        let audit_json = r#"{
            "title": "Simple Mod",
            "description": "Plain text description",
            "custom_author": "Tester",
            "settings": [
                { "type": "Boolean", "name": "hard", "title": { "En": "Hard", "Sc": "困难" }, "default": false },
                { "type": "Enum", "name": "mode", "title": "Mode", "options": [{ "En": "Easy", "Ja": "簡単" }, "Normal"], "default": 1, "extra_flag": 42 }
            ]
        }"#;
        let parsed: MissionMetaV3 = match serde_json::from_str(audit_json) {
            Ok(v) => v,
            Err(e) => panic!("parse dual-form meta failed: {e}"),
        };
        assert_eq!(
            parsed.title,
            Some(LocalizedText::Plain("Simple Mod".to_string()))
        );
        assert_eq!(
            parsed.extra.get("custom_author"),
            Some(&serde_json::json!("Tester"))
        );
        let roundtrip_json = match serde_json::to_string_pretty(&parsed) {
            Ok(s) => s,
            Err(e) => panic!("serialize MissionMetaV3 failed: {e}"),
        };
        let reparsed: MissionMetaV3 = match serde_json::from_str(&roundtrip_json) {
            Ok(v) => v,
            Err(e) => panic!("reparse MissionMetaV3 failed: {e}"),
        };
        assert_eq!(parsed, reparsed);

        // 2) 官方真实示例 Test/meta.json 与 MessengerExample/meta.json
        let catalog = ApiCatalog::global();
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let test_mod_dir = manifest_dir.join("docs").join("examples").join("Test");
        if test_mod_dir.is_dir() {
            let Ok(proj) = ProjectV3::open(test_mod_dir, catalog) else {
                panic!("ProjectV3::open(docs/examples/Test) failed");
            };
            assert!(proj.meta.is_some());
        }
        let msg_mod_dir = manifest_dir
            .join("docs")
            .join("examples")
            .join("MessengerExample");
        if msg_mod_dir.is_dir() {
            let Ok(proj) = ProjectV3::open(msg_mod_dir, catalog) else {
                panic!("ProjectV3::open(docs/examples/MessengerExample) failed");
            };
            assert!(proj.meta.is_some());
        }
    }

    #[test]
    fn test_p1_3_export_self_nesting_guard_and_case_insensitive_modules() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p1_3_guard");
        let Ok(mut proj) = ProjectV3::create(&temp.path, "Demo") else {
            panic!("create failed");
        };

        // 导出到工程目录自身或其子目录 dist 必须拦截
        assert!(proj.export(&proj.root, catalog).is_err());
        assert!(proj.export(&proj.root.join("dist"), catalog).is_err());
        assert!(!proj.root.join("dist").exists());

        // add_module 大小写不敏感拦截
        assert!(proj.add_module("Main").is_err());

        // 磁盘同时存在 Main.code 与 .cm2editor/main.code.json 时归并为 1 个模块
        let case_dir = temp.path.join("CaseProj");
        let case_editor = case_dir.join(EDITOR_DIR);
        if std::fs::create_dir_all(&case_editor).is_err() {
            panic!("mkdir case failed");
        }
        let doc = GraphDocumentV3::new(MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            ..MissionModule::default()
        });
        let doc_json = match doc.to_json_pretty() {
            Ok(j) => j,
            Err(e) => panic!("serialize doc failed: {e}"),
        };
        if std::fs::write(case_dir.join("Main.code"), "").is_err() {
            panic!("write Main.code failed");
        }
        if std::fs::write(case_editor.join("main.code.json"), doc_json).is_err() {
            panic!("write main.code.json failed");
        }
        let Ok(reopened) = ProjectV3::open(case_dir, catalog) else {
            panic!("open CaseProj failed");
        };
        assert_eq!(reopened.modules.len(), 1);
        assert!(reopened.get_module("main").is_some());
        assert!(reopened.get_module("MAIN").is_some());
    }

    #[test]
    fn test_p1_a_update_earlier_module_catches_cross_file_collision() {
        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p1_a_collision");
        let Ok(mut proj) = ProjectV3::create(&temp.path, "CrossFileProj") else {
            panic!("create failed");
        };
        if let Err(e) = proj.add_module("common") {
            panic!("add_module(common) failed: {e}");
        }
        // common 字母序排在 main 前面
        assert_eq!(proj.modules[0].name, "common");
        assert_eq!(proj.modules[1].name, "main");

        let main_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            functions: vec![FunctionBlock {
                id: "fn_m".to_string(),
                name: "shared_fn".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            ..MissionModule::default()
        };
        if let Err(e) = proj.update_module_graph("main", main_mod, ViewportV3::default(), catalog)
        {
            panic!("update main failed: {e}");
        }

        // 编辑字母序在前的 common 加入同名 shared_fn：必须报错拦截，且不能篡改 common
        let colliding_common = MissionModule {
            id: "mod_common".to_string(),
            name: "common".to_string(),
            functions: vec![FunctionBlock {
                id: "fn_c".to_string(),
                name: "shared_fn".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            ..MissionModule::default()
        };
        assert!(
            proj.update_module_graph("common", colliding_common, ViewportV3::default(), catalog)
                .is_err()
        );
        assert!(
            proj.get_module("common")
                .is_some_and(|m| m.document.module.functions.is_empty())
        );

        // P2-3: 不存在中间目录再 `..` 回到工程目录内部时同样拦截 export
        assert!(
            proj.export(&proj.root.join("missing_sub").join("..").join("dist"), catalog)
                .is_err()
        );
    }

    #[test]
    fn test_p1_4_update_module_graph_avoids_cross_file_macro_label_collision() {
        use crate::graph::v3::{MissionFlow, Node, NodeKind, ParamValue, PhaseBlock};

        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p1_4_macro_symbol");
        let Ok(mut proj) = ProjectV3::create(&temp.path, "MacroCollisionProj") else {
            panic!("create failed");
        };
        if let Err(e) = proj.add_module("common") {
            panic!("add_module(common) failed: {e}");
        }

        // common 定义与首个 wait_seconds 续接标签同名的顶层函数 __cm2_wait_next_1
        let common_mod = MissionModule {
            id: "mod_common".to_string(),
            name: "common".to_string(),
            functions: vec![FunctionBlock {
                id: "fn_c".to_string(),
                name: "__cm2_wait_next_1".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            ..MissionModule::default()
        };
        if let Err(e) =
            proj.update_module_graph("common", common_mod, ViewportV3::default(), catalog)
        {
            panic!("update common failed: {e}");
        }

        // main 中加入 wait_seconds：实时更新预览与 save() 落盘均应避让为 __cm2_wait_next_2
        let mut step_body = BlockGraph::new();
        let mut n_wait = Node::new(
            "n_w",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait
            .params
            .insert("seconds".to_string(), ParamValue::number(1.0));
        let _ = step_body.add_node(n_wait);

        let main_mod = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            flows: vec![MissionFlow {
                id: "f1".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: step_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            ..MissionModule::default()
        };
        if let Err(e) = proj.update_module_graph("main", main_mod, ViewportV3::default(), catalog)
        {
            panic!("update main failed: {e}");
        }

        let Some(main_file) = proj.get_module("main") else {
            panic!("main module missing");
        };
        let preview_code = main_file.code_text.clone();
        assert!(preview_code.contains("__cm2_wait_next_2:"));
        assert!(!preview_code.contains("__cm2_wait_next_1:"));

        if let Err(e) = proj.save(catalog) {
            panic!("save failed: {e}");
        }
        let Ok(disk_code) = std::fs::read_to_string(proj.root.join("main.code")) else {
            panic!("read main.code failed");
        };
        assert_eq!(
            normalize_newlines(&disk_code),
            normalize_newlines(&preview_code)
        );
    }

    #[test]
    fn test_p2_4_open_detects_external_edit_even_when_sibling_module_invalid() {
        use crate::graph::v3::{Node, NodeKind};

        let catalog = ApiCatalog::global();
        let temp = TempDirGuard::new("cm2_p2_4_open_dirty");
        let Ok(mut proj) = ProjectV3::create(&temp.path, "PartialInvalidProj") else {
            panic!("create failed");
        };
        if let Err(e) = proj.add_module("broken") {
            panic!("add_module(broken) failed: {e}");
        }
        if let Err(e) = proj.save(catalog) {
            panic!("initial save failed: {e}");
        }

        // 让 broken.code.json 校验失败（存在未知 API 节点）
        let mut broken_mod = MissionModule {
            id: "mod_broken".to_string(),
            name: "broken".to_string(),
            ..MissionModule::default()
        };
        let _ = broken_mod.init.add_node(Node::new(
            "n_bad",
            NodeKind::ApiCall {
                api_id: "nonexistent_api_for_p2_4".to_string(),
            },
        ));
        let broken_doc = GraphDocumentV3::new(broken_mod);
        let Ok(broken_json) = broken_doc.to_json_pretty() else {
            panic!("serialize broken_doc failed");
        };
        if let Err(e) = std::fs::write(
            proj.root.join(EDITOR_DIR).join("broken.code.json"),
            broken_json,
        ) {
            panic!("write broken.code.json failed: {e}");
        }

        // 同时在磁盘上手动改写合法模块 main.code
        let hand_edited_main = "# externally edited by modder\nLog(\"hello\")\n";
        if let Err(e) = std::fs::write(proj.root.join("main.code"), hand_edited_main) {
            panic!("write main.code failed: {e}");
        }

        let Ok(reopened) = ProjectV3::open(proj.root.clone(), catalog) else {
            panic!("reopen failed");
        };
        let Some(main_reopened) = reopened.get_module("main") else {
            panic!("missing main on reopen");
        };
        assert!(
            main_reopened.code_text_dirty,
            "external edit to valid main.code must be detected even if sibling broken.code.json is invalid"
        );
        assert_eq!(main_reopened.code_text, hand_edited_main);
    }
}
