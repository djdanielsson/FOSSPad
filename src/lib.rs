//! FOSSPad backend library.
//!
//! The library owns every filesystem and git operation used by the Rune UI.  It has no
//! dependency on any webview or IPC layer and can be reused by tests, CLI tools, or other
//! front ends.

extern crate self as fosspad_lib;

pub mod app;
pub mod credentials;
pub mod frontmatter;
pub mod git;
pub mod recent;
pub mod search;
pub mod settings;
pub mod workspace;

pub use credentials::{
    clear_git_credentials, load_git_credentials, save_git_credentials, CredentialsSummary,
    EncryptedCredentials, GitCredentials,
};
pub use frontmatter::{
    join_frontmatter, set_yaml_tags_in_frontmatter, split_document, split_frontmatter,
    yaml_tags_from_frontmatter, FrontMatterDocument,
};
pub use git::{
    git_clone, git_commit_and_push, git_env_for_settings, git_init, git_pull, git_set_remote,
    git_status, maybe_inject_token_in_url, GitStatus,
};
pub use search::{
    get_backlinks, get_page_tags, search_by_tag, search_workspace, set_page_tags, SearchResult,
    TagSearchResult,
};
pub use settings::{
    default_settings, load_settings, save_settings, EditorSettings, GitSettings, Settings,
    ThemeSettings,
};
pub use workspace::{
    create_notebook, create_page, create_section, create_workspace, delete_notebook, delete_page,
    delete_section, expand_tilde, import_markdown_files, load_workspace, read_page, rename_page,
    save_page, slugify, NotebookInfo, NotebookMeta, PageInfo, SectionInfo, Workspace,
};

/// Version reported by the UI's about dialog.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
