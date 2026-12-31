mod agent;
mod changes;
mod cloudflare;
mod computer;
mod conversation;
mod creating;
mod direct;
mod elsewhere;
mod file_management;
mod files;
mod github;
mod host;
mod host_relay;
mod https;
mod new_devices;
mod notes;
mod pages;
mod requests;
mod secrets;
mod service_setup;
mod shells;
mod ssh;
mod talking_elsewhere;
mod terminal;
mod upkeep;
mod usage;
mod workspaces;

pub use agent::FakeAgent;
pub use changes::{FakeChanges, FakeFile};
pub use cloudflare::{CLOUDFLARE_TOKEN, FakeCloudflare, PERSONAL};
pub use computer::{Computer, Timers};
pub use conversation::FakeMessage;
pub use creating::{FakeProject, chat_fields, refused, source_choices};
pub use direct::HostHere;
pub use elsewhere::{FakeOtherChat, FakeSource};
pub use file_management::FakeFileManagement;
pub use files::FakeFiles;
pub use github::{FakeGitHub, FakeRelease};
pub use host::{APP_KEY, FakeChat, FakeHost, Herdr, PAIRING_KEY, Relay, Reply, TOKEN};
pub use host_relay::FakeHostRelay;
pub use https::Certificate;
pub use new_devices::FakeNewDevices;
pub use notes::FakeNotes;
pub use pages::FakePages;
pub use purrdr_relay_client::test_support::DialError;
pub use purrdr_relay_client::{Error, ThisComputer};
pub use purrdr_relay_wire::pairing_wire::FailureReason;
pub use requests::{
    FakeReply, FakeRequests, REQUEST_FEATURES, approval, asked_elsewhere, questions,
    screen_approval,
};
pub use secrets::MemorySecrets;
pub use service_setup::{Installing, Removing, ServiceSetup};
pub use shells::FakeShells;
pub use ssh::{HostKey, HostsOverSsh, SIGN_IN_PAGE};
pub use terminal::FakeTerminal;
pub use upkeep::{FakeTool, FakeUpkeep};
pub use usage::{FakePlan, FakeUsage};
pub use workspaces::{
    FakeSession, FakeUpload, claude_controls, claude_offers, command, git_not_installed,
    git_refused, herdr_error, may_have_reached_herdr, worktrees_open,
};
