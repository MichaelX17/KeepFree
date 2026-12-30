use keepfree_core::login_helper::{run_login_helper, LoginHelperOutcome, LoginStore};
use keepfree_core::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementScanProgress,
    AchievementScanSummary, AppSettings, DetectedGogLibrary, ExportFormat, GameRecord,
    LocalSteamAccount, MatchStatus, PasteImportResult, SteamCefAccess, SyncProgressEvent,
    SyncSummary,
};
use keepfree_core::service::KeepFreeService;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::Semaphore;

#[derive(Debug)]
pub enum WorkerCommand {
    LoadInitial,
    CheckSteamCef,
    SyncLibrary,
    RefreshDeals,
    ImportPasted {
        raw_text: String,
        run_gog_check: bool,
    },
    SaveSettings(Box<AppSettings>),
    ClearLibrary,
    DetectLocalSteamAccounts(Option<String>),
    DetectLocalGogLibrary,
    SetMatchOverride {
        steam_appid: u32,
        status: Option<MatchStatus>,
    },
    SetManualGogOverride {
        steam_appid: u32,
        status: Option<MatchStatus>,
        gog_url: Option<String>,
    },
    ToggleOwnedOnGog {
        steam_appid: u32,
        owned: bool,
    },
    ToggleSkipped {
        steam_appid: u32,
        skipped: bool,
    },
    ExportToPath {
        path: PathBuf,
        format: ExportFormat,
    },
    ExportToDesktop(ExportFormat),
    StartGogWindowLogin,
    SubmitGogManualCode(String),
    LogoutGog,
    StartSteamWindowLogin,
    LoadAchievementSummaries(AchievementPlatform),
    OpenGameAchievements {
        platform: AchievementPlatform,
        game_id: String,
        force_refresh: bool,
    },
    ScanAllAchievements {
        platform: AchievementPlatform,
        rescan_existing: bool,
    },
    CancelAchievementScan,
    FetchAchievementIcon {
        url: String,
    },
}

#[derive(Debug)]
pub enum WorkerEvent {
    DataLoaded {
        games: Vec<GameRecord>,
        settings: AppSettings,
    },
    SteamCefStatus(SteamCefAccess),
    SyncProgress(SyncProgressEvent),
    SyncFinished(Result<SyncSummary, String>),
    RefreshFinished(Result<SyncSummary, String>),
    PasteFinished(Result<PasteImportResult, String>),
    SettingsSaved(Result<AppSettings, String>),
    LibraryCleared(Result<(), String>),
    LocalSteamAccountsDetected(Result<Vec<LocalSteamAccount>, String>),
    LocalGogDetected(Result<DetectedGogLibrary, String>),
    OverrideError(String),
    ManualOverrideSaved(Result<(), String>),
    ExportFinished(Result<String, String>),
    GogLoginWindowResult {
        outcome: Result<String, String>,
        reveal_browser_fallback: bool,
    },
    GogLoggedOut(Result<(), String>),
    SteamLoginWindowResult {
        outcome: Result<(usize, usize, Option<String>), String>,
        cancelled: bool,
    },
    AchievementSummariesLoaded {
        platform: AchievementPlatform,
        summaries: Vec<AchievementGameSummary>,
    },
    AchievementSummaryUpdated(AchievementGameSummary),
    AchievementScanProgress(AchievementScanProgress),
    AchievementScanFinished(Result<AchievementScanSummary, String>),
    GameAchievementsCached {
        platform: AchievementPlatform,
        game_id: String,
        summary: Option<AchievementGameSummary>,
        items: Vec<AchievementRecord>,
        will_fetch: bool,
    },
    GameAchievementsFetched {
        platform: AchievementPlatform,
        game_id: String,
        result: Result<(AchievementGameSummary, Vec<AchievementRecord>), String>,
    },
    AchievementIconDecoded {
        url: String,
        image: Option<egui::ColorImage>,
    },
}

pub struct BackgroundWorker {
    runtime: Arc<Runtime>,
    service: Arc<KeepFreeService>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    ctx: egui::Context,
    scan_cancel: Arc<AtomicBool>,
    icon_semaphore: Arc<Semaphore>,
}

impl BackgroundWorker {
    pub fn new(service: Arc<KeepFreeService>, ctx: egui::Context) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()
                .expect("Failed to initialize Tokio runtime"),
        );
        let (tx, rx) = mpsc::channel();
        Self {
            runtime,
            service,
            tx,
            rx,
            ctx,
            scan_cancel: Arc::new(AtomicBool::new(false)),
            icon_semaphore: Arc::new(Semaphore::new(8)),
        }
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }

    pub fn send(&self, cmd: WorkerCommand) {
        if matches!(cmd, WorkerCommand::CancelAchievementScan) {
            self.scan_cancel.store(true, Ordering::SeqCst);
            return;
        }
        let svc = Arc::clone(&self.service);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let scan_cancel = Arc::clone(&self.scan_cancel);
        let icon_semaphore = Arc::clone(&self.icon_semaphore);
        let emit = move |ev: WorkerEvent| {
            let _ = tx.send(ev);
            ctx.request_repaint();
        };

        self.runtime.spawn(async move {
            match cmd {
                WorkerCommand::LoadInitial => {
                    let s = Arc::clone(&svc);
                    let (games, settings) = tokio::task::spawn_blocking(move || {
                        (
                            s.list_games().unwrap_or_default(),
                            s.get_settings().unwrap_or_default(),
                        )
                    })
                    .await
                    .unwrap_or_default();
                    emit(WorkerEvent::DataLoaded { games, settings });
                }
                WorkerCommand::CheckSteamCef => {
                    let s = Arc::clone(&svc);
                    let status = tokio::task::spawn_blocking(move || s.check_steam_cef())
                        .await
                        .unwrap_or(SteamCefAccess::Closed);
                    emit(WorkerEvent::SteamCefStatus(status));
                }
                WorkerCommand::SyncLibrary => {
                    let emit_p = emit.clone();
                    let res = svc
                        .sync_library(move |ev| emit_p(WorkerEvent::SyncProgress(ev)))
                        .await;
                    if res.is_ok() {
                        let games = svc.list_games().unwrap_or_default();
                        let settings = svc.get_settings().unwrap_or_default();
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::SyncFinished(res));
                }
                WorkerCommand::RefreshDeals => {
                    let emit_p = emit.clone();
                    let res = svc
                        .refresh_deals(move |ev| emit_p(WorkerEvent::SyncProgress(ev)))
                        .await;
                    if res.is_ok() {
                        let games = svc.list_games().unwrap_or_default();
                        let settings = svc.get_settings().unwrap_or_default();
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::RefreshFinished(res));
                }
                WorkerCommand::ImportPasted {
                    raw_text,
                    run_gog_check,
                } => {
                    let emit_p = emit.clone();
                    let res = svc
                        .import_pasted_games(&raw_text, run_gog_check, move |ev| {
                            emit_p(WorkerEvent::SyncProgress(ev))
                        })
                        .await;
                    if res.is_ok() {
                        let games = svc.list_games().unwrap_or_default();
                        let settings = svc.get_settings().unwrap_or_default();
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::PasteFinished(res));
                }
                WorkerCommand::SaveSettings(settings) => {
                    let s = Arc::clone(&svc);
                    let res = tokio::task::spawn_blocking(move || s.save_settings(&settings))
                        .await
                        .unwrap_or_else(|e| Err(format!("Worker panicked: {}", e)));
                    emit(WorkerEvent::SettingsSaved(res));
                }
                WorkerCommand::ClearLibrary => {
                    let s = Arc::clone(&svc);
                    let (res, reloaded) = tokio::task::spawn_blocking(move || {
                        let res = s.clear_library();
                        let reloaded = if res.is_ok() {
                            Some((
                                s.list_games().unwrap_or_default(),
                                s.get_settings().unwrap_or_default(),
                            ))
                        } else {
                            None
                        };
                        (res, reloaded)
                    })
                    .await
                    .unwrap_or_else(|e| (Err(format!("Worker panicked: {}", e)), None));
                    if let Some((games, settings)) = reloaded {
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::LibraryCleared(res));
                }
                WorkerCommand::DetectLocalSteamAccounts(path) => {
                    let s = Arc::clone(&svc);
                    let res =
                        tokio::task::spawn_blocking(move || s.detect_local_steam_accounts(path))
                            .await
                            .unwrap_or_else(|e| Err(format!("Worker panicked: {}", e)));
                    emit(WorkerEvent::LocalSteamAccountsDetected(res));
                }
                WorkerCommand::DetectLocalGogLibrary => {
                    let s = Arc::clone(&svc);
                    let res = tokio::task::spawn_blocking(move || s.detect_local_gog_library())
                        .await
                        .unwrap_or_else(|e| Err(format!("Worker panicked: {}", e)));
                    emit(WorkerEvent::LocalGogDetected(res));
                }
                WorkerCommand::SetMatchOverride {
                    steam_appid,
                    status,
                } => {
                    let s = Arc::clone(&svc);
                    if let Ok(Err(e)) = tokio::task::spawn_blocking(move || {
                        s.set_match_override(steam_appid, status)
                    })
                    .await
                    {
                        emit(WorkerEvent::OverrideError(e));
                    }
                }
                WorkerCommand::SetManualGogOverride {
                    steam_appid,
                    status,
                    gog_url,
                } => {
                    let s = Arc::clone(&svc);
                    let (res, reloaded) = tokio::task::spawn_blocking(move || {
                        let res = s.set_manual_gog_override(steam_appid, status, gog_url);
                        let reloaded = if res.is_ok() {
                            Some((
                                s.list_games().unwrap_or_default(),
                                s.get_settings().unwrap_or_default(),
                            ))
                        } else {
                            None
                        };
                        (res, reloaded)
                    })
                    .await
                    .unwrap_or_else(|e| (Err(format!("Worker panicked: {}", e)), None));
                    if let Some((games, settings)) = reloaded {
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::ManualOverrideSaved(res));
                }
                WorkerCommand::ToggleOwnedOnGog { steam_appid, owned } => {
                    let s = Arc::clone(&svc);
                    if let Ok(Err(e)) = tokio::task::spawn_blocking(move || {
                        s.toggle_owned_on_gog(steam_appid, owned)
                    })
                    .await
                    {
                        emit(WorkerEvent::OverrideError(e));
                    }
                }
                WorkerCommand::ToggleSkipped {
                    steam_appid,
                    skipped,
                } => {
                    let s = Arc::clone(&svc);
                    if let Ok(Err(e)) = tokio::task::spawn_blocking(move || {
                        s.toggle_skipped(steam_appid, skipped)
                    })
                    .await
                    {
                        emit(WorkerEvent::OverrideError(e));
                    }
                }
                WorkerCommand::ExportToPath { path, format } => {
                    let s = Arc::clone(&svc);
                    let res =
                        tokio::task::spawn_blocking(move || s.export_report(&path, format))
                            .await
                            .unwrap_or_else(|e| Err(format!("Worker panicked: {}", e)));
                    emit(WorkerEvent::ExportFinished(res));
                }
                WorkerCommand::ExportToDesktop(format) => {
                    let s = Arc::clone(&svc);
                    let res =
                        tokio::task::spawn_blocking(move || s.export_report_to_desktop(format))
                            .await
                            .unwrap_or_else(|e| Err(format!("Worker panicked: {}", e)));
                    emit(WorkerEvent::ExportFinished(res));
                }
                WorkerCommand::StartGogWindowLogin => {
                    let outcome = tokio::task::spawn_blocking(|| run_login_helper(LoginStore::Gog))
                        .await
                        .unwrap_or_else(|e| {
                            LoginHelperOutcome::Failed(format!("Login worker panicked: {}", e))
                        });
                    match outcome {
                        LoginHelperOutcome::GogCode(code) => {
                            match svc.login_gog_with_code(&code).await {
                                Ok(sess) => {
                                    let games = svc.list_games().unwrap_or_default();
                                    let settings = svc.get_settings().unwrap_or_default();
                                    emit(WorkerEvent::DataLoaded { games, settings });
                                    emit(WorkerEvent::GogLoginWindowResult {
                                        outcome: Ok(sess.username),
                                        reveal_browser_fallback: false,
                                    });
                                }
                                Err(e) => emit(WorkerEvent::GogLoginWindowResult {
                                    outcome: Err(e),
                                    reveal_browser_fallback: true,
                                }),
                            }
                        }
                        LoginHelperOutcome::Cancelled => emit(WorkerEvent::GogLoginWindowResult {
                            outcome: Err(String::new()),
                            reveal_browser_fallback: false,
                        }),
                        LoginHelperOutcome::MissingHelper => {
                            emit(WorkerEvent::GogLoginWindowResult {
                                outcome: Err(
                                    "Login helper (keepfree-login) was not found next to the app. Use the browser paste method below."
                                        .to_string(),
                                ),
                                reveal_browser_fallback: true,
                            });
                        }
                        LoginHelperOutcome::MissingWebView(msg)
                        | LoginHelperOutcome::Failed(msg) => {
                            emit(WorkerEvent::GogLoginWindowResult {
                                outcome: Err(msg),
                                reveal_browser_fallback: true,
                            });
                        }
                        LoginHelperOutcome::SteamSession(_) => {}
                    }
                }
                WorkerCommand::SubmitGogManualCode(code_or_url) => {
                    match svc.login_gog_with_code(&code_or_url).await {
                        Ok(sess) => {
                            let games = svc.list_games().unwrap_or_default();
                            let settings = svc.get_settings().unwrap_or_default();
                            emit(WorkerEvent::DataLoaded { games, settings });
                            emit(WorkerEvent::GogLoginWindowResult {
                                outcome: Ok(sess.username),
                                reveal_browser_fallback: false,
                            });
                        }
                        Err(e) => emit(WorkerEvent::GogLoginWindowResult {
                            outcome: Err(e),
                            reveal_browser_fallback: true,
                        }),
                    }
                }
                WorkerCommand::LogoutGog => {
                    let res = svc.logout_gog();
                    if res.is_ok() {
                        let games = svc.list_games().unwrap_or_default();
                        let settings = svc.get_settings().unwrap_or_default();
                        emit(WorkerEvent::DataLoaded { games, settings });
                    }
                    emit(WorkerEvent::GogLoggedOut(res));
                }
                WorkerCommand::StartSteamWindowLogin => {
                    let outcome =
                        tokio::task::spawn_blocking(|| run_login_helper(LoginStore::Steam))
                            .await
                            .unwrap_or_else(|e| {
                                LoginHelperOutcome::Failed(format!("Login worker panicked: {}", e))
                            });
                    match outcome {
                        LoginHelperOutcome::SteamSession(payload) => {
                            match svc.apply_steam_web_login(payload).await {
                                Ok(counts) => {
                                    let games = svc.list_games().unwrap_or_default();
                                    let settings = svc.get_settings().unwrap_or_default();
                                    emit(WorkerEvent::DataLoaded { games, settings });
                                    emit(WorkerEvent::SteamLoginWindowResult {
                                        outcome: Ok(counts),
                                        cancelled: false,
                                    });
                                }
                                Err(e) => emit(WorkerEvent::SteamLoginWindowResult {
                                    outcome: Err(e),
                                    cancelled: false,
                                }),
                            }
                        }
                        LoginHelperOutcome::Cancelled => emit(WorkerEvent::SteamLoginWindowResult {
                            outcome: Err(String::new()),
                            cancelled: true,
                        }),
                        LoginHelperOutcome::MissingHelper => {
                            emit(WorkerEvent::SteamLoginWindowResult {
                                outcome: Err(
                                    "Login helper (keepfree-login) was not found next to the app. Open Steam locally (zero-login) or add a Steam Web API key."
                                        .to_string(),
                                ),
                                cancelled: false,
                            });
                        }
                        LoginHelperOutcome::MissingWebView(msg)
                        | LoginHelperOutcome::Failed(msg) => {
                            emit(WorkerEvent::SteamLoginWindowResult {
                                outcome: Err(msg),
                                cancelled: false,
                            });
                        }
                        LoginHelperOutcome::GogCode(_) => {}
                    }
                }
                WorkerCommand::LoadAchievementSummaries(platform) => {
                    let s = Arc::clone(&svc);
                    let summaries = tokio::task::spawn_blocking(move || {
                        s.list_achievement_summaries(platform).unwrap_or_default()
                    })
                    .await
                    .unwrap_or_default();
                    emit(WorkerEvent::AchievementSummariesLoaded {
                        platform,
                        summaries,
                    });
                }
                WorkerCommand::OpenGameAchievements {
                    platform,
                    game_id,
                    force_refresh,
                } => {
                    let s = Arc::clone(&svc);
                    let gid = game_id.clone();
                    let (cached_summary, cached_items) = tokio::task::spawn_blocking(move || {
                        s.list_game_achievements(platform, &gid)
                            .unwrap_or((None, Vec::new()))
                    })
                    .await
                    .unwrap_or((None, Vec::new()));
                    let needs_fetch = force_refresh
                        || cached_summary.as_ref().is_none_or(|s| {
                            matches!(
                                s.status,
                                keepfree_core::models::AchievementSyncStatus::NotScanned
                                    | keepfree_core::models::AchievementSyncStatus::Error
                            )
                        });
                    emit(WorkerEvent::GameAchievementsCached {
                        platform,
                        game_id: game_id.clone(),
                        summary: cached_summary,
                        items: cached_items,
                        will_fetch: needs_fetch,
                    });
                    if needs_fetch {
                        let result = svc.fetch_game_achievements(platform, &game_id).await;
                        emit(WorkerEvent::GameAchievementsFetched {
                            platform,
                            game_id,
                            result,
                        });
                    }
                }
                WorkerCommand::ScanAllAchievements {
                    platform,
                    rescan_existing,
                } => {
                    scan_cancel.store(false, Ordering::SeqCst);
                    let emit_p = emit.clone();
                    let emit_s = emit.clone();
                    let res = svc
                        .scan_all_achievements(
                            platform,
                            rescan_existing,
                            scan_cancel,
                            move |p| emit_p(WorkerEvent::AchievementScanProgress(p)),
                            move |s| emit_s(WorkerEvent::AchievementSummaryUpdated(s)),
                        )
                        .await;
                    emit(WorkerEvent::AchievementScanFinished(res));
                }
                WorkerCommand::CancelAchievementScan => {}
                WorkerCommand::FetchAchievementIcon { url } => {
                    let Ok(_permit) = icon_semaphore.acquire_owned().await else {
                        return;
                    };
                    let decoded = match svc.fetch_achievement_icon(&url).await {
                        Ok(bytes) => tokio::task::spawn_blocking(move || {
                            let img = image::load_from_memory(&bytes).ok()?;
                            let resized = if img.width() > 64 || img.height() > 64 {
                                img.thumbnail(64, 64).to_rgba8()
                            } else {
                                img.to_rgba8()
                            };
                            let size = [resized.width() as usize, resized.height() as usize];
                            Some(egui::ColorImage::from_rgba_unmultiplied(
                                size,
                                resized.as_raw(),
                            ))
                        })
                        .await
                        .ok()
                        .flatten(),
                        Err(_) => None,
                    };
                    emit(WorkerEvent::AchievementIconDecoded {
                        url,
                        image: decoded,
                    });
                }
            }
        });
    }
}
