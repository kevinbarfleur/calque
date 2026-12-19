//! The smallest app that embeds the control server: it serves its profile
//! (`LEVELSMITH_PROFILE_DIR`), reports the launch variables it received in
//! `state.get`, and quits on `app.quit`. The command line's end-to-end tests
//! launch it with `appctl launch --exe`; the desktop app follows the same
//! steps on its windows.

use async_trait::async_trait;
use control::api::*;
use control::discovery::{
    AGENT_TOKEN_VARIABLE, AGENT_URL_VARIABLE, BACKGROUND_VARIABLE, PROFILE_VARIABLE,
};
use control::wire::Tree;
use control::{Error, EventStream, Handler, Outcome, Server, ServerOptions};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

struct Stub {
    profile: PathBuf,
    quit: Arc<Notify>,
}

fn unsupported<T>() -> Outcome<T> {
    Err(Error::unsupported("the stub app has no window"))
}

#[async_trait]
impl Handler for Stub {
    async fn app_info(&self) -> Outcome<AppInfo> {
        Ok(AppInfo::current(
            "Stub",
            env!("CARGO_PKG_VERSION"),
            Some(self.profile.clone()),
        ))
    }

    async fn app_quit(&self) -> Outcome<Empty> {
        // Quit after the answer is on its way.
        let quit = self.quit.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            quit.notify_one();
        });
        Ok(Empty {})
    }

    async fn profile_paths(&self) -> Outcome<ProfilePaths> {
        Ok(ProfilePaths::new(&self.profile))
    }

    async fn window_list(&self) -> Outcome<WindowList> {
        Ok(WindowList::default())
    }

    async fn window_focus(&self, _: WindowParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn window_resize(&self, _: ResizeParams) -> Outcome<WindowInfo> {
        unsupported()
    }

    async fn window_move(&self, _: MoveParams) -> Outcome<WindowInfo> {
        unsupported()
    }

    async fn window_minimize(&self, _: WindowParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn window_maximize(&self, _: WindowParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn window_close(&self, _: WindowParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn window_scheme(&self, _: SchemeParams) -> Outcome<SchemeResult> {
        unsupported()
    }

    async fn ui_snapshot(&self, _: Option<WindowId>) -> Outcome<Tree> {
        Ok(Tree::default())
    }

    async fn ui_click(&self, _: ClickParams) -> Outcome<Pointed> {
        unsupported()
    }

    async fn ui_hover(&self, _: HoverParams) -> Outcome<Pointed> {
        unsupported()
    }

    async fn ui_press(&self, _: PressParams) -> Outcome<Pointed> {
        unsupported()
    }

    async fn ui_release(&self, _: ReleaseParams) -> Outcome<Pointed> {
        unsupported()
    }

    async fn ui_drag(&self, _: DragParams) -> Outcome<Dragged> {
        unsupported()
    }

    async fn ui_scroll(&self, _: ScrollParams) -> Outcome<Pointed> {
        unsupported()
    }

    async fn ui_focus(&self, _: FocusParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn ui_key(&self, _: KeyParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn ui_type(&self, _: TypeParams) -> Outcome<Empty> {
        unsupported()
    }

    async fn ui_screenshot(&self, _: ScreenshotParams) -> Outcome<Screenshot> {
        unsupported()
    }

    async fn command_list(&self, _: CommandListParams) -> Outcome<CommandList> {
        Ok(CommandList::default())
    }

    async fn command_run(&self, params: CommandRunParams) -> Outcome<Empty> {
        Err(Error::not_found(format!("no command `{}`", params.id)))
    }

    async fn state(&self) -> Outcome<Value> {
        let variable = |name: &str| std::env::var(name).ok();
        Ok(json!({
            "launch": {
                "profile": variable(PROFILE_VARIABLE),
                "agent_url": variable(AGENT_URL_VARIABLE),
                "agent_token": variable(AGENT_TOKEN_VARIABLE),
                "background": variable(BACKGROUND_VARIABLE),
            }
        }))
    }

    async fn events_subscribe(&self, _: SubscribeParams) -> Outcome<EventStream> {
        unsupported()
    }

    async fn log_tail(&self, _: LogTailParams) -> Outcome<LogTail> {
        Ok(LogTail::default())
    }

    async fn perf_sample(&self, _: PerfParams) -> Outcome<PerfSample> {
        unsupported()
    }
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let Some(profile) = std::env::var_os(PROFILE_VARIABLE) else {
        eprintln!("stub_app needs {PROFILE_VARIABLE}");
        return std::process::ExitCode::from(2);
    };
    let profile = PathBuf::from(profile);
    let quit = Arc::new(Notify::new());
    let handler = Arc::new(Stub {
        profile: profile.clone(),
        quit: quit.clone(),
    });
    let server = match Server::start(
        handler,
        ServerOptions::new(&profile, env!("CARGO_PKG_VERSION")),
    )
    .await
    {
        Ok(server) => server,
        Err(error) => {
            eprintln!("stub_app: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    quit.notified().await;
    server.shutdown().await;
    std::process::ExitCode::SUCCESS
}
