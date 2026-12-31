use leptos::prelude::*;

use wasm_bindgen_futures::spawn_local;
use crate::auth::AuthSheet;
use crate::bridge;
use crate::state::{AppCtx, FriendEntry, Mode};
use crate::ui::{avatar_static, icon, Sheet, Tone};
use opu_core::{format_number, DayStatus, FriendSummary};

const RECENT_LABEL_DONE: &str = "Erledigt";

fn recent_label(s: DayStatus) -> &'static str {
    match s {
        DayStatus::Done => RECENT_LABEL_DONE,
        DayStatus::Joker => "Joker",
        DayStatus::Open => "Offen",
        DayStatus::Pending => "Heute offen",
        DayStatus::Future => "Kommt noch",
    }
}

#[component]
fn FriendDetail(friend: FriendEntry, sent: bool, on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let busy = RwSignal::new(false);
    let name = friend.display_name.clone();
    let username = friend.username.clone();
    let fid = friend.id;
    let summary = friend.summary.clone();
    let sent_sig = RwSignal::new(sent);

    let nudge_click = move |_| {
        if busy.get_untracked() || sent_sig.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match app.nudge(fid).await {
                Ok(()) => {
                    sent_sig.set(true);
                    app.toast("Angestupst", Tone::Success);
                }
                Err(e) => app.toast(&e.message, Tone::Error),
            }
            busy.set(false);
        });
    };

    let summary_view = match summary {
        Some(s) => {
            let today_line = if s.ended {
                "Jahr abgeschlossen".to_string()
            } else if s.today_complete {
                format!("Heute erledigt: {} {}", s.today_target, s.exercise)
            } else if s.day_number.is_some() {
                format!("Heute: {} von {} {}", s.today_done, s.today_target, s.exercise)
            } else {
                "Noch nicht gestartet".to_string()
            };
            let proof_note = if s.today_proof_required && !s.today_complete && s.day_number.is_some() {
                " · Videobeweis offen"
            } else {
                ""
            };
            let percent = format!("{}", s.percent_days).replace('.', ",");
            let week = if s.week_elapsed > 0 { format!("{}/{}", s.week_done, s.week_elapsed) } else { "–".to_string() };
            let recent = s.recent.iter().map(|d| {
                let title = format!(
                    "{}.{}. · {}",
                    d.date.get(8..10).unwrap_or(""),
                    d.date.get(5..7).unwrap_or(""),
                    recent_label(d.status)
                );
                view! { <span class=format!("hm-cell hm-{}", status_class(d.status)) title=title></span> }
            }).collect_view();
            view! {
                <div>
                    <div class="friend-today">
                        <span class=if s.today_complete { "friend-today-dot is-done" } else { "friend-today-dot" } aria-hidden="true"></span>
                        {format!("{}{}", today_line, proof_note)}
                    </div>
                    <div class="friend-stats">
                        <div><span class="summary-num">{week}</span><span class="summary-label">"Diese Woche"</span></div>
                        <div><span class="summary-num">{format!("{} %", percent)}</span><span class="summary-label">"Jahr erledigt"</span></div>
                        <div><span class="summary-num">{s.current_streak.to_string()}</span><span class="summary-label">"Serie"</span></div>
                        <div><span class="summary-num">{format_number(s.total_reps as f64)}</span><span class="summary-label">{format!("{} gesamt", s.exercise)}</span></div>
                        <div><span class="summary-num">{s.verified_days.to_string()}</span><span class="summary-label">"Tage KI-belegt"</span></div>
                        <div><span class="summary-num">{s.longest_streak.to_string()}</span><span class="summary-label">"Längste Serie"</span></div>
                    </div>
                    <div class="recent-block">
                        <div class="field-label">"Letzte 14 Tage"</div>
                        <div class="recent-strip" aria-label="Letzte 14 Tage">{recent}</div>
                    </div>
                </div>
            }.into_any()
        }
        None => view! { <p class="sheet-lede">"Dieser Freund hat noch keine Challenge gestartet."</p> }.into_any(),
    };

    view! {
        <Sheet title="Freund".to_string() on_close=on_close>
            <div class="friend-detail">
                <div class="friend-head">
                    {avatar_static(&name, 56)}
                    <div>
                        <div class="friend-name">{name.clone()}</div>
                        <div class="friend-handle">{format!("@{}", username)}</div>
                    </div>
                </div>
                {summary_view}
                <button type="button" class="btn btn-primary btn-block" on:click=nudge_click disabled=move || sent_sig.get() || busy.get() data-testid="friend-detail-nudge">
                    {icon("hand", 17, 1.75)}
                    {move || if sent_sig.get() { " Heute angestupst" } else { " Anstupsen" }}
                </button>
                <p class="form-foot">"Ein Anstupser pro Freund und Tag. Er erscheint in der App des Freundes."</p>
            </div>
        </Sheet>
    }
}

fn status_class(s: DayStatus) -> &'static str {
    match s {
        DayStatus::Done => "done",
        DayStatus::Joker => "joker",
        DayStatus::Open => "open",
        DayStatus::Pending => "pending",
        DayStatus::Future => "future",
    }
}

#[component]
pub fn FriendsScreen() -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let auth_mode = RwSignal::new(None::<&'static str>);
    let add_input = RwSignal::new(String::new());
    let adding = RwSignal::new(false);
    let responding = RwSignal::new(None::<i64>);
    let nudging_id = RwSignal::new(None::<i64>);
    let detail_id = RwSignal::new(None::<i64>);

    let open_register = move |_| auth_mode.set(Some("register"));
    let open_login = move |_| auth_mode.set(Some("login"));

    let handle_add = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let username = add_input.get_untracked().trim().to_string();
        if username.is_empty() || adding.get_untracked() {
            return;
        }
        adding.set(true);
        spawn_local(async move {
            match app.add_friend(username).await {
                Ok(status) => {
                    app.toast(
                        if status == "accepted" { "Ihr seid jetzt Freunde" } else { "Anfrage gesendet" },
                        Tone::Success,
                    );
                    add_input.set(String::new());
                }
                Err(e) => app.toast(&e.message, Tone::Error),
            }
            adding.set(false);
        });
    };

    let on_add_input = move |ev| {
        let clean: String = event_target_value(&ev)
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
            .take(20)
            .collect();
        add_input.set(clean);
    };

    let copy_handle = move |_| {
        let user = app.state.get_untracked().user();
        let Some(user) = user else { return };
        let text = format!("Trainier mit mir bei Open Push-Up: @{}", user.username);
        spawn_local(async move {
            let ok = bridge::wait(bridge::copy_text(&text)).await.ok().and_then(|v| v.as_bool()).unwrap_or(false);
            if ok {
                app.toast("Einladung kopiert", Tone::Success);
            } else {
                app.toast(&format!("Dein @Name: @{}", user.username), Tone::Default);
            }
        });
    };

    let content = move || {
        let st = app.state.get();
        if st.mode != Mode::Account {
            return view! {
                <div class="screen">
                    <header class="screen-head">
                        <div>
                            <h1 class="screen-title">"Freunde"</h1>
                            <p class="screen-sub">"Gemeinsam dranbleiben"</p>
                        </div>
                    </header>
                    <section class="glass friends-intro">
                        <div class="friends-art" aria-hidden="true">{icon("users", 34, 1.5)}</div>
                        <h2 class="intro-title">"Allein trainieren. Oder mit Freunden."</h2>
                        <p class="sheet-lede">
                            "Mit Konto siehst du, wie weit deine Freunde sind, wer diese Woche vorn liegt und kannst sie anstupsen. Dein Fortschritt von diesem Gerät wird übernommen."
                        </p>
                        <button type="button" class="btn btn-primary btn-block" on:click=open_register data-testid="friends-register">"Konto erstellen"</button>
                        <button type="button" class="btn btn-glass btn-block" on:click=open_login data-testid="friends-login">"Anmelden"</button>
                    </section>
                    <p class="fineprint">"Ohne Konto bleibt alles lokal und offline. Nichts wird hochgeladen."</p>
                </div>
            }.into_any();
        }

        let me = st.me_summary();
        let user = st.user();
        let display_name = st.display_name();
        let handle = user.as_ref().map(|u| u.username.clone()).unwrap_or_default();
        let payload = st.friends.clone().unwrap_or_default();
        let sent_today = payload.sent_today.clone();
        let friend_list = payload.friends.clone();
        let incoming = payload.incoming.clone();
        let outgoing = payload.outgoing.clone();

        // Rows: me + friends, sorted like v1.
        struct Row {
            key: String,
            is_self: bool,
            id: Option<i64>,
            name: String,
            username: String,
            summary: Option<FriendSummary>,
        }
        let mut rows: Vec<Row> = vec![Row {
            key: "me".into(),
            is_self: true,
            id: None,
            name: display_name.clone(),
            username: handle.clone(),
            summary: me,
        }];
        for f in &friend_list {
            rows.push(Row {
                key: format!("f{}", f.id),
                is_self: false,
                id: Some(f.id),
                name: f.display_name.clone(),
                username: f.username.clone(),
                summary: f.summary.clone(),
            });
        }
        let ratio = |s: &Option<FriendSummary>| -> f64 {
            match s {
                Some(s) if s.week_elapsed > 0 => s.week_done as f64 / s.week_elapsed as f64,
                _ => -1.0,
            }
        };
        rows.sort_by(|a, b| {
            let (ra, rb) = (ratio(&a.summary), ratio(&b.summary));
            if (rb - ra).abs() > 1e-12 {
                return rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal);
            }
            let da = a.summary.as_ref().map(|s| s.days_done).unwrap_or(-1);
            let db = b.summary.as_ref().map(|s| s.days_done).unwrap_or(-1);
            if db != da {
                return db.cmp(&da);
            }
            a.name.cmp(&b.name)
        });

        let detail_row = detail_id
            .get()
            .and_then(|id| friend_list.iter().find(|f| f.id == id).cloned());
        let rows_view = rows.into_iter().enumerate().map(|(index, row)| {
            let s = row.summary.clone();
            let nudged = row.id.map(|id| sent_today.contains(&id)).unwrap_or(false);
            let row_class = if row.is_self { "lb-row is-me" } else { "lb-row" };
            let name_for_avatar = row.name.clone();
            let sub = match &s {
                Some(s) => format!("Jahr {} % · Serie {}", format!("{}", s.percent_days).replace('.', ","), s.current_streak),
                None => "Noch kein Stand".to_string(),
            };
            let score = match &s {
                Some(s) => format!("{}/{}", s.week_done, s.week_elapsed),
                None => "–".to_string(),
            };
            let open_id = row.id;
            let open_enabled = !row.is_self && row.id.is_some();
            let open_click = move |_| {
                if open_enabled {
                    if let Some(id) = open_id {
                        detail_id.set(Some(id));
                    }
                }
            };
            let nudge_id = row.id;
            let nudge_disabled = nudged || nudging_id.get() == nudge_id;
            let nudge_click = move |_| {
                let Some(id) = nudge_id else { return };
                if nudging_id.get_untracked().is_some() {
                    return;
                }
                nudging_id.set(Some(id));
                spawn_local(async move {
                    match app.nudge(id).await {
                        Ok(()) => app.toast("Angestupst", Tone::Success),
                        Err(e) => app.toast(&e.message, Tone::Error),
                    }
                    nudging_id.set(None);
                });
            };
            let display_row_name = if row.is_self { "Du".to_string() } else { row.name.clone() };
            let nudge_aria = if nudged { format!("{} heute schon angestupst", row.name) } else { format!("{} anstupsen", row.name) };
            view! {
                <div class=row_class data-testid=format!("lb-row-{}", if row.username.is_empty() { "me".to_string() } else { row.username.clone() })>
                    <span class="lb-rank">{(index + 1).to_string()}</span>
                    {avatar_static(&name_for_avatar, 36)}
                    <button type="button" class="lb-main" on:click=open_click disabled=!open_enabled aria-label=if row.is_self { "Du".to_string() } else { format!("{} öffnen", row.name) }>
                        <span class="lb-name">{display_row_name}</span>
                        <span class="lb-sub">{sub}</span>
                    </button>
                    <div class="lb-right">
                        <span class="lb-score">{score}</span>
                        <span class="lb-score-label">"Tage"</span>
                    </div>
                    {if row.is_self || row.id.is_none() {
                        view! { <span class="nudge-slot" aria-hidden="true"></span> }.into_any()
                    } else {
                        view! {
                            <button
                                type="button"
                                class=if nudged { "nudge-btn is-done" } else { "nudge-btn" }
                                aria-label=nudge_aria
                                title=if nudged { "Heute schon angestupst" } else { "Anstupsen" }
                                disabled=nudge_disabled
                                on:click=nudge_click
                                data-testid=format!("nudge-{}", row.username)
                            >
                                {if nudged { icon("check", 16, 2.0) } else { icon("hand", 16, 1.75) }}
                            </button>
                        }.into_any()
                    }}
                </div>
            }
        }).collect_view();

        let incoming_view = (!incoming.is_empty()).then(|| {
            let items = incoming.iter().map(|req| {
                let rid = req.request_id;
                let accept_click = move |_| {
                    if responding.get_untracked().is_some() {
                        return;
                    }
                    responding.set(Some(rid));
                    spawn_local(async move {
                        match app.respond_request(rid, true).await {
                            Ok(()) => app.toast("Freund hinzugefügt", Tone::Default),
                            Err(e) => app.toast(&e.message, Tone::Error),
                        }
                        responding.set(None);
                    });
                };
                let decline_click = move |_| {
                    if responding.get_untracked().is_some() {
                        return;
                    }
                    responding.set(Some(rid));
                    spawn_local(async move {
                        match app.respond_request(rid, false).await {
                            Ok(()) => app.toast("Anfrage abgelehnt", Tone::Default),
                            Err(e) => app.toast(&e.message, Tone::Error),
                        }
                        responding.set(None);
                    });
                };
                view! {
                    <div class="request-row">
                        {avatar_static(&req.display_name, 36)}
                        <div class="request-copy">
                            <div class="request-name">{req.display_name.clone()}</div>
                            <div class="request-handle">{format!("@{}", req.username)}</div>
                        </div>
                        <button type="button" class="btn btn-primary btn-small" on:click=accept_click disabled=move || responding.get() == Some(rid) data-testid=format!("accept-{}", req.username)>"Annehmen"</button>
                        <button type="button" class="btn-quiet btn-small" on:click=decline_click disabled=move || responding.get() == Some(rid)>"Ablehnen"</button>
                    </div>
                }
            }).collect_view();
            view! {
                <section class="glass request-card">
                    <h2 class="card-title">"Anfragen"</h2>
                    {items}
                </section>
            }
        });

        let outgoing_line = (!outgoing.is_empty()).then(|| {
            let names: Vec<String> = outgoing.iter().map(|o| format!("@{}", o.username)).collect();
            view! { <p class="outgoing-line">{format!("Wartet auf Antwort: {}", names.join(", "))}</p> }
        });

        let error_view = st.friends_error.clone().map(|e| view! {
            <p class="form-error form-error-card" role="alert">{e}</p>
        });

        let list_view = if friend_list.is_empty() {
            view! {
                <section class="glass empty-card">
                    <h2 class="card-title">"Noch keine Freunde"</h2>
                    <p class="sheet-lede">"Teile deinen @Namen "<strong>{format!("@{}", handle)}</strong>" oder gib oben den @Namen eines Freundes ein."</p>
                </section>
            }.into_any()
        } else {
            view! {
                <section class="glass leaderboard" aria-label="Bestenliste dieser Woche">
                    <div class="card-head">
                        <h2 class="card-title">"Diese Woche"</h2>
                        <span class="card-caption">"Tage erledigt"</span>
                    </div>
                    <div class="lb-list">{rows_view}</div>
                    <p class="lb-foot">"Tippe auf einen Freund für Details. Ein Tipp auf die Hand stupst an."</p>
                </section>
            }.into_any()
        };

        view! {
            <div class="screen">
                <header class="screen-head">
                    <div>
                        <h1 class="screen-title">"Freunde"</h1>
                        <p class="screen-sub">"Diese Woche · erledigte Tage"</p>
                    </div>
                </header>

                <section class="glass me-card">
                    {avatar_static(&display_name, 48)}
                    <div class="me-copy">
                        <div class="me-name">{display_name.clone()}</div>
                        <div class="me-handle">{format!("@{}", handle)}</div>
                    </div>
                    <button type="button" class="btn btn-glass btn-small" on:click=copy_handle aria-label="Einladung kopieren">
                        {icon("copy", 15, 1.75)} " Einladen"
                    </button>
                </section>

                {incoming_view}

                <form class="add-friend" on:submit=handle_add novalidate>
                    <div class="input-wrap add-friend-input">
                        <span class="input-prefix" aria-hidden="true">"@"</span>
                        <input class="input input-with-prefix" autocapitalize="none" autocomplete="off" spellcheck="false" placeholder="name eines Freundes" aria-label="Name des Freundes" prop:value=move || add_input.get() on:input=on_add_input data-testid="friend-input" />
                    </div>
                    <button type="submit" class="btn btn-glass add-friend-btn" disabled=move || adding.get() || add_input.get().trim().is_empty() data-testid="friend-add">
                        {icon("user-plus", 17, 1.75)}
                        {move || if adding.get() { " …" } else { " Anfragen" }}
                    </button>
                </form>

                {outgoing_line}
                {error_view}
                {list_view}
            </div>
        }.into_any()
    };

    view! {
        <div class="friends-root">
            {content}
            {move || detail_row_sheet(app, detail_id)}
            {move || auth_mode.get().map(|m| view! { <AuthSheet initial_mode=m on_close=Callback::new(move |_| auth_mode.set(None)) /> })}
        </div>
    }
}

fn detail_row_sheet(app: AppCtx, detail_id: RwSignal<Option<i64>>) -> Option<AnyView> {
    let id = detail_id.get()?;
    let st = app.state.get();
    let payload = st.friends.clone().unwrap_or_default();
    let friend = payload.friends.into_iter().find(|f| f.id == id)?;
    let sent = payload.sent_today.contains(&id);
    let close = Callback::new(move |_| detail_id.set(None));
    Some(view! { <FriendDetail friend=friend sent=sent on_close=close /> }.into_any())
}
