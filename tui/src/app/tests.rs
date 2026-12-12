use super::*;
use ratatui::{backend::TestBackend, Terminal};
#[path = "../../../tests/support/mod.rs"]
mod support;

fn key(app: &mut App, code: KeyCode) {
    app.handle_event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}
fn ctrl(app: &mut App, c: char) {
    app.handle_event(Event::Key(KeyEvent::new(
        KeyCode::Char(c),
        KeyModifiers::CONTROL,
    )));
}
fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        key(app, KeyCode::Char(c));
    }
}
fn render(app: &App, width: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(width, 30)).unwrap();
    term.draw(|f| crate::ui::draw(f, app, &crate::ui::Theme::from_config(&app.config.theme)))
        .unwrap();
    term.backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}
fn fixture() -> (tempfile::TempDir, App) {
    let dir = support::fixture();
    let mut app = App::new(Config::default(), None);
    app.repo = Some(TaskRepo::open(dir.path()).unwrap());
    app.enter_task_list(None, None);
    ctrl(&mut app, 'v');
    type_text(&mut app, "sample");
    assert!(render(&app, 100).contains("sample"));
    key(&mut app, KeyCode::Enter);
    assert!(render(&app, 100).contains("sample"));
    (dir, app)
}

#[test]
fn setup_and_small_terminal() {
    let mut app = App::new(Config::default(), None);
    assert!(render(&app, 50).contains("Terminal too small"));
    type_text(&mut app, "missing-path");
    assert!(render(&app, 100).contains("missing-path"));
    key(&mut app, KeyCode::Enter);
    assert!(matches!(app.screen, Screen::Setup { error: Some(_), .. }));
}
#[test]
fn detail_shortcuts_persist_and_tabs_render() {
    let (_dir, mut app) = fixture();
    type_text(&mut app, "d234");
    assert!(matches!(app.screen, Screen::Detail { .. }));
    assert!(render(&app, 100).contains("sample"));
    let task = app
        .repo
        .as_ref()
        .unwrap()
        .list_tasks()
        .unwrap()
        .0
        .pop()
        .unwrap();
    assert!(task.ai_flagged);
    assert_eq!(task.status, TaskStatus::InProgress);
    assert_ne!(task.priority, Priority::Normal);
    type_text(&mut app, "a");
    key(&mut app, KeyCode::Tab);
    assert!(matches!(app.screen, Screen::PlannerView { .. }));
    assert!(render(&app, 100).contains("sample"));
    key(&mut app, KeyCode::Tab);
    assert!(app.context == TaskContext::Backlog);
    assert!(!render(&app, 100).contains("sample"));
}
#[test]
fn filter_and_confirmation_paths() {
    let (_dir, mut app) = fixture();
    type_text(&mut app, "/xyz");
    assert!(!render(&app, 100).contains("sample"));
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Esc); // First Esc clears text, second leaves filter mode.
    ctrl(&mut app, 't');
    assert!(matches!(app.screen, Screen::SyncConfirm));
    render(&app, 80);
    key(&mut app, KeyCode::Esc);
    for (response, remaining) in [('n', 1), ('y', 0)] {
        ctrl(&mut app, 'd');
        assert!(matches!(app.screen, Screen::DeleteConfirm { .. }));
        render(&app, 80);
        type_text(&mut app, &response.to_string());
        assert_eq!(
            app.repo.as_ref().unwrap().list_tasks().unwrap().0.len(),
            remaining
        );
    }
}
#[test]
fn empty_user_search_cannot_release_task() {
    let (_dir, mut app) = fixture();
    ctrl(&mut app, 'r');
    type_text(&mut app, "zzz");
    render(&app, 80);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.repo.as_ref().unwrap().list_tasks().unwrap().0.len(), 1);
}

#[test]
fn editor_reads_latest_and_an_unchanged_exit_preserves_bytes() {
    let (_dir, app) = fixture();
    let repo = app.repo.as_ref().unwrap();
    let t = repo.list_tasks().unwrap().0.pop().unwrap();
    let path = repo.find_task_file_path(&t.id).unwrap();
    repo.update_task(
        &t.id,
        TaskPatch {
            description: Some(Some("new body".into())),
            ..Default::default()
        },
    )
    .unwrap();
    let before = fs::read(&path).unwrap();
    assert!(!editor::edit(repo, &t.id, |p| {
        assert!(fs::read_to_string(p)?.contains("new body"));
        Ok(())
    })
    .unwrap());
    assert!(editor::edit(repo, &t.id, |_| Err(std::io::Error::other("failed editor"))).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn editor_conflict_or_deletion_retains_draft() {
    for delete in [false, true] {
        let (_dir, app) = fixture();
        let repo = app.repo.as_ref().unwrap();
        let id = repo.list_tasks().unwrap().0.pop().unwrap().id;
        let mut draft = PathBuf::new();
        let err = editor::edit(repo, &id, |p| {
            draft = p.to_owned();
            fs::write(p, "# draft\n\n## Description:\n\nunsaved")?;
            if delete {
                repo.delete_task(&id).unwrap();
            } else {
                repo.update_task(
                    &id,
                    TaskPatch {
                        title: Some("theirs".into()),
                        ..Default::default()
                    },
                )
                .unwrap();
            }
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains(draft.to_str().unwrap()));
        assert!(fs::read_to_string(&draft).unwrap().contains("unsaved"));
        fs::remove_file(draft).unwrap();
        if delete {
            assert!(repo.get_task(&id).is_err());
        } else {
            assert_eq!(repo.get_task(&id).unwrap().title, "theirs");
        }
    }
}

#[test]
fn unavailable_cake_keeps_slice_visible_and_selectable() {
    let (dir, mut app) = fixture();
    let repo = app.repo.as_ref().unwrap();
    let id = repo.list_tasks().unwrap().0.pop().unwrap().id;
    repo.update_task(
        &id,
        TaskPatch {
            cake_id: Some(Some("missing".into())),
            ..Default::default()
        },
    )
    .unwrap();
    fs::create_dir(dir.path().join("cakes")).unwrap();
    fs::write(dir.path().join("cakes/bad.md"), "broken").unwrap();
    app.enter_task_list(None, Some(&id));
    assert!(render(&app, 100).contains("sample"));
    key(&mut app, KeyCode::Char('d'));
    assert!(matches!(app.screen, Screen::Detail { .. }));
}

#[test]
fn quit_can_be_cancelled_or_leave_work_uncommitted() {
    let (dir, mut app) = fixture();
    for key_code in [KeyCode::Esc, KeyCode::Enter] {
        assert!(!app.should_quit);
        ctrl(&mut app, 'q');
        assert!(matches!(app.screen, Screen::PushPrompt));
        render(&app, 80);
        key(&mut app, key_code);
    }
    assert!(app.should_quit);
    assert!(TaskRepo::open(dir.path())
        .unwrap()
        .has_local_changes()
        .unwrap());
}

#[test]
fn successful_editor_save_reparses_bites() {
    let (_dir, app) = fixture();
    let repo = app.repo.as_ref().unwrap();
    let id = repo.list_tasks().unwrap().0.pop().unwrap().id;
    assert!(editor::edit(repo, &id, |p| {
        fs::write(p, "# changed\n\n## Description:\n\n!bite test\n")
    })
    .unwrap());
    let saved = repo.get_task(&id).unwrap();
    assert_eq!(saved.title, "changed");
    assert_eq!(saved.bites[0].text, "test");
}
