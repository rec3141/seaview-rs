use super::*;
fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}
fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) {
    draw_frame(ctx, app, events, None)
}
fn draw_frame(ctx: &Context, app: &mut App, events: Vec<Event>, menu: Option<Action>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
            events,
            ..Default::default()
        },
        |ctx| app.draw(ctx, menu),
    );
}
fn demo() -> (Context, App) {
    let ctx = Context::default();
    let mut a = App::new(&ctx, None);
    let initial = formats::parse(">one\nTTTTTT\n>two\nAAAAAA\n>three\nCCCCCC\n>four\nGGGGGG")
        .unwrap()
        .0;
    a.document(initial, "demo".into());
    frame(&ctx, &mut a, vec![]);
    (ctx, a)
}
#[test]
fn batched_edits_follow_input_order() {
    let (ctx, mut a) = demo();
    a.overwrite = true;
    frame(
        &ctx,
        &mut a,
        vec![Event::Text("A".into()), Event::Text("CG".into())],
    );
    assert_eq!(a.a.rows[0].text(), "ACGTTT");
    frame(&ctx, &mut a, vec![key(Key::Space, Modifiers::NONE); 3]);
    assert_eq!(a.a.rows[0].text(), "ACG---TTT");
    frame(
        &ctx,
        &mut a,
        vec![
            key(Key::Space, Modifiers::NONE),
            key(Key::ArrowRight, Modifiers::NONE),
        ],
    );
    assert_eq!(a.a.rows[0].text(), "ACG----TTT");
    assert_eq!(a.col, 8);
}
#[test]
fn undo_and_redo_follow_tree() {
    let (ctx, mut a) = demo();
    let original = tree::parse("(one,(two,three),four);").unwrap();
    a.tree = Some(original.clone());
    a.tab = Tab::Tree;
    a.act(&ctx, Action::Flip).unwrap();
    let reversed = a.tree.clone();
    draw_frame(
        &ctx,
        &mut a,
        vec![key(Key::Z, Modifiers::COMMAND)],
        cfg!(target_os = "macos").then_some(Action::Undo),
    );
    assert_eq!(a.tree, Some(original));
    assert!(!a.tree_dirty);
    draw_frame(
        &ctx,
        &mut a,
        vec![key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
        cfg!(target_os = "macos").then_some(Action::Redo),
    );
    assert_eq!(a.tree, reversed);
    assert!(a.tree_dirty);
}
#[test]
fn paste_is_undoable_and_read_only_views_are_protected() {
    let (ctx, mut a) = demo();
    let paste = Event::Paste(">pasted\nTTTT".into());
    frame(&ctx, &mut a, vec![paste.clone()]);
    assert_eq!(a.a.rows.len(), 5);
    assert_eq!(a.selection, [4]);
    a.act(&ctx, Action::Undo).unwrap();
    a.act(&ctx, Action::Reference).unwrap();
    frame(&ctx, &mut a, vec![paste]);
    assert_eq!(a.a.rows.len(), 4);
    assert!(!a.dirty);
}
fn grid(ctx: &Context, a: &mut App, modifiers: Modifiers, events: Vec<Event>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
            events,
            modifiers,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                crate::grid::show(ui, a, &crate::chrome::palette(false))
            });
        },
    );
}
fn gesture(ctx: &Context, a: &mut App, start: Pos2, end: Pos2) {
    gesture_with(ctx, a, start, end, Modifiers::NONE)
}
fn gesture_with(ctx: &Context, a: &mut App, start: Pos2, end: Pos2, modifiers: Modifiers) {
    let click = |pos: Pos2, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    };
    grid(ctx, a, modifiers, vec![]);
    grid(
        ctx,
        a,
        modifiers,
        vec![Event::PointerMoved(start), click(start, true)],
    );
    if start != end {
        grid(ctx, a, modifiers, vec![Event::PointerMoved(end)])
    }
    grid(ctx, a, modifiers, vec![click(end, false)]);
}
#[test]
fn track_click_and_row_drag_use_the_correct_target() {
    let (ctx, mut a) = demo();
    a.a.meta.tracks.insert("score".into(), "123456".into());
    a.prefs.zoom = 1.;
    let p = pos2(257., 79. + 4. * 24. + 12.);
    gesture(&ctx, &mut a, p, p);
    assert!(matches!(a.next.take(), Some(Action::Track(0))));
    assert_eq!(a.row, 0);
    let start = pos2(45., 79. + 2. * 24. + 12.);
    let end = start + vec2(0., 24.);
    gesture(&ctx, &mut a, start, end);
    assert_eq!(a.selection, [2, 3]);
    a.select(1, Modifiers::SHIFT);
    assert_eq!(a.selection, [1, 2]);
}
#[test]
fn numeric_edits_are_atomic_and_not_doubled() {
    let (ctx, mut a) = demo();
    let initial = a.a.clone();
    let plain = Modifiers::NONE;
    frame(
        &ctx,
        &mut a,
        vec![
            key(Key::Num4, plain),
            Event::Text("4".into()),
            key(Key::Num5, plain),
            Event::Text("5".into()),
            key(Key::Minus, plain),
            Event::Text("-".into()),
        ],
    );
    assert_eq!(a.col, 45);
    assert_eq!(a.a.rows[0].seq.len(), 51);
    a.act(&ctx, Action::Undo).unwrap();
    assert_eq!(a.a, initial);
    frame(
        &ctx,
        &mut a,
        vec![
            Event::Text("3".into()),
            key(Key::Plus, Modifiers::SHIFT),
            Event::Text("+".into()),
        ],
    );
    assert_eq!(a.a.rows[0].text(), "TTTTTT");
    assert_eq!(a.a.rows[2].text(), "---CCCCCC");
    frame(
        &ctx,
        &mut a,
        vec![
            Event::Text("3".into()),
            key(Key::Minus, Modifiers::SHIFT),
            Event::Text("_".into()),
        ],
    );
    assert_eq!(a.a, initial);
    frame(
        &ctx,
        &mut a,
        vec![Event::Text("4".into()), key(Key::ArrowRight, plain)],
    );
    assert_eq!(a.col, 4);
    frame(&ctx, &mut a, vec![key(Key::Backspace, plain)]);
    assert_eq!(a.a, initial);
    assert!(a.error);
}
#[test]
fn row_moves_keep_groups_and_selected_order() {
    let (ctx, mut a) = demo();
    a.a.meta.groups.insert("pair".into(), vec![0, 2]);
    a.select(2, Modifiers::NONE);
    a.select(0, Modifiers::COMMAND);
    frame(&ctx, &mut a, vec![key(Key::ArrowDown, Modifiers::ALT)]);
    assert_eq!(a.selection, [1, 3]);
    assert_eq!(a.a.meta.groups["pair"], [1, 3]);
    assert_eq!(a.a.rows[1].name, "one");
    assert_eq!(a.a.rows[3].name, "three");
    a.act(&ctx, Action::DropRows(0)).unwrap();
    assert_eq!(a.selection, [0, 1]);
    assert_eq!(a.a.meta.groups["pair"], [0, 1]);
}
#[test]
fn dna_entry_and_column_navigation() {
    let (ctx, mut a) = demo();
    a.prefs.keys.dna = crate::shortcuts::Dna::Gatc;
    a.overwrite = true;
    frame(
        &ctx,
        &mut a,
        vec![
            Event::Text("hjkl".into()),
            key(Key::Space, Modifiers::NONE),
            Event::Text(" ".into()),
        ],
    );
    assert_eq!(a.a.rows[0].text(), "GATCNT");
    frame(&ctx, &mut a, vec![key(Key::ArrowLeft, Modifiers::SHIFT); 2]);
    assert_eq!(a.range, Some((3, 5)));
    frame(&ctx, &mut a, vec![key(Key::ArrowRight, Modifiers::SHIFT)]);
    assert_eq!(a.range, Some((4, 5)));
    a.query = "T".into();
    frame(
        &ctx,
        &mut a,
        vec![key(Key::G, Modifiers::COMMAND | Modifiers::SHIFT)],
    );
    assert_eq!(a.col, 2);
    frame(&ctx, &mut a, vec![key(Key::G, Modifiers::COMMAND)]);
    assert_eq!(a.col, 5);
}

#[test]
fn ruler_drag_add_resize_and_toggle() {
    let (ctx, mut a) = demo();
    let left = f32::from(a.prefs.name_width);
    let site = |j: usize| pos2(left + (j as f32 + 0.5) * 17., 34.);
    gesture(&ctx, &mut a, site(0), site(1));
    assert_eq!(a.marked(), [0, 1]);
    gesture_with(&ctx, &mut a, site(4), site(5), Modifiers::COMMAND);
    assert_eq!(a.marked(), [0, 1, 4, 5]);
    gesture(&ctx, &mut a, site(1), site(2));
    assert_eq!(a.marked(), [0, 1, 2, 4, 5]);
    gesture_with(&ctx, &mut a, site(4), site(4), Modifiers::COMMAND);
    assert_eq!(a.marked(), [0, 1, 2, 5]);
}

#[test]
fn drag_selected_names_moves_the_block_and_classic_clicks_toggle() {
    let (ctx, mut a) = demo();
    let row = |i: usize| pos2(45., 91. + i as f32 * 24.);
    a.prefs.keys.classic = true;
    gesture(&ctx, &mut a, row(1), row(1));
    assert_eq!(a.selection, [0, 1]);
    gesture(&ctx, &mut a, row(0), row(3) + vec2(0., 5.));
    let action = a.next.take().unwrap();
    assert!(matches!(action, Action::DropRows(4)));
    a.act(&ctx, action).unwrap();
    assert_eq!(a.selection, [2, 3]);
    assert_eq!(a.a.rows[2].name, "one");
    a.act(&ctx, Action::Undo).unwrap();
    assert_eq!(a.a.rows[0].name, "one");
}

#[test]
fn dot_hits_use_gapped_sites_and_branch_selection_is_additive() {
    let (ctx, mut a) = demo();
    crate::plots::link_rows(&mut a, vec![1, 2], true);
    assert_eq!(a.selection, [0, 1, 2]);
    crate::plots::link_rows(&mut a, vec![0, 2], true);
    assert_eq!(a.selection, [1]);
    a.document(
        formats::parse(">x\nA-CGT\n>y\nAC-GT").unwrap().0,
        "gapped".into(),
    );
    a.prefs.word = 2;
    a.tab = Tab::Dot;
    frame(&ctx, &mut a, vec![]);
    let dot = a.dot_cache.as_ref().unwrap();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 400.));
    assert_eq!(dot.nearest(pos2(150., 150.), rect), Some([2, 1]));
    assert_eq!(dot.nearest(pos2(350., 50.), rect), None);
}

#[test]
fn search_and_modal_focus_protect_the_alignment() {
    let (ctx, mut a) = demo();
    a.overwrite = true;
    let original = a.a.clone();
    draw_frame(
        &ctx,
        &mut a,
        vec![key(Key::F, Modifiers::COMMAND), Event::Text("A".into())],
        cfg!(target_os = "macos").then_some(Action::Find),
    );
    frame(
        &ctx,
        &mut a,
        vec![
            Event::Text("C".into()),
            Event::Paste("G".into()),
            key(Key::Space, Modifiers::NONE),
        ],
    );
    assert!(a.query.contains("CG"));
    assert_eq!(a.a, original);
    a.act(&ctx, Action::Help).unwrap();
    frame(
        &ctx,
        &mut a,
        vec![Event::Text("AA".into()), key(Key::Minus, Modifiers::NONE)],
    );
    assert_eq!(a.a, original);
}

#[test]
fn scroll_repeat_zoom_and_page_navigation() {
    let ctx = Context::default();
    let mut a = App::new(&ctx, None);
    frame(&ctx, &mut a, vec![]);
    a.scroll = Vec2::ZERO;
    let page = a.input.page;
    frame(
        &ctx,
        &mut a,
        vec![
            Event::Text("2".into()),
            key(Key::CloseBracket, Modifiers::NONE),
            Event::Text("]".into()),
        ],
    );
    assert_eq!(a.scroll.x, 170.);
    frame(&ctx, &mut a, vec![key(Key::PageDown, Modifiers::NONE)]);
    assert_eq!(a.row, page);
    frame(&ctx, &mut a, vec![key(Key::Plus, Modifiers::COMMAND)]);
    assert_eq!(a.prefs.zoom, 1.1);
    frame(&ctx, &mut a, vec![key(Key::Num0, Modifiers::COMMAND)]);
    assert_eq!(a.prefs.zoom, 1.);
}

#[test]
fn native_menu_undo_targets_a_focused_text_field() {
    let (ctx, mut a) = demo();
    a.act(&ctx, Action::Gap).unwrap();
    let edited = a.a.clone();
    draw_frame(&ctx, &mut a, vec![], Some(Action::Find));
    frame(&ctx, &mut a, vec![Event::Text("CG".into())]);
    assert_eq!(a.query, "CG");
    draw_frame(&ctx, &mut a, vec![], Some(Action::Undo));
    assert_eq!(a.a, edited);
    assert_eq!(a.query, "");
    draw_frame(&ctx, &mut a, vec![], Some(Action::Redo));
    assert_eq!(a.query, "CG");
}
