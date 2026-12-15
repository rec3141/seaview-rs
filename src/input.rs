use super::*;
use crate::shortcuts::Dna;

pub struct State {
    pub count: usize,
    pub drag: Option<crate::grid::Drag>,
    pub context_track: Option<usize>,
    pub page: usize,
    pub column_anchor: Option<usize>,
    pub cycle: i8,
    pub dot_zoom: f32,
}
impl Default for State {
    fn default() -> Self {
        Self {
            count: 0,
            page: 1,
            drag: None,
            context_track: None,
            column_anchor: None,
            cycle: 0,
            dot_zoom: 1.,
        }
    }
}

pub(super) fn previous(seq: &[u8], end: usize, query: &str, skip_gaps: bool) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let mut indices = vec![];
    let mut chars = vec![];
    for (i, &c) in seq.iter().enumerate() {
        if c != b'-' || !skip_gaps || query.contains('-') {
            indices.push(i);
            chars.push(c.to_ascii_uppercase());
        }
    }
    chars
        .windows(query.len())
        .zip(indices)
        .rev()
        .find_map(|(s, i)| (i < end && s == query.as_bytes()).then_some(i))
}

impl App {
    pub(super) fn move_rows(&mut self, action: Action) {
        let mut order: Vec<_> = (0..self.a.rows.len()).collect();
        let mut selected = vec![false; order.len()];
        for &i in &self.selection {
            selected[i] = true
        }
        match action {
            Action::DropRows(target) => {
                let target = target.min(order.len());
                let at = selected[..target].iter().filter(|&&x| !x).count();
                order.retain(|&i| !selected[i]);
                let mut block = self.selection.clone();
                block.sort_unstable();
                order.splice(at..at, block);
            }
            Action::Up => {
                for i in 1..order.len() {
                    if selected[order[i]] && !selected[order[i - 1]] {
                        order.swap(i, i - 1)
                    }
                }
            }
            Action::Down => {
                for i in (1..order.len()).rev() {
                    if !selected[order[i]] && selected[order[i - 1]] {
                        order.swap(i, i - 1)
                    }
                }
            }
            _ => unreachable!(),
        }
        self.row = order.iter().position(|&i| i == self.row).unwrap();
        self.selection = order
            .iter()
            .enumerate()
            .filter_map(|(j, &i)| selected[i].then_some(j))
            .collect();
        self.a = self.a.select_data(&order, &[]);
    }
    fn dna(&self) -> Dna {
        if self.overwrite && !self.a.protein {
            self.prefs.keys.dna
        } else {
            Dna::Off
        }
    }
    fn escape(&mut self, ctx: &Context) -> Result<()> {
        if std::mem::take(&mut self.input.count) > 0 {
            return Ok(());
        }
        match self.tab {
            Tab::Tree if !self.view.focus.is_empty() => {
                self.view.focus.pop();
            }
            Tab::Tree if self.view.tool != crate::plots::Tool::Rotate => {
                self.view.tool = crate::plots::Tool::Rotate
            }
            Tab::Dot | Tab::Tree if !self.standalone => {
                self.act(ctx, Action::View(Tab::Alignment))?
            }
            Tab::Alignment if self.reference.is_some() => self.act(ctx, Action::Reference)?,
            Tab::Alignment if self.nucleotide.is_some() => self.act(ctx, Action::Protein(0))?,
            Tab::Alignment if self.overwrite => self.overwrite = false,
            Tab::Alignment => {
                self.range = None;
                self.mask.clear();
                self.input.column_anchor = None;
                self.select(self.row, Modifiers::NONE);
            }
            _ => (),
        }
        Ok(())
    }
    fn move_cursor(&mut self, key: Key, shift: bool) {
        let count = std::mem::take(&mut self.input.count).max(1);
        let last = self.sites.len() - 1;
        let before = self.col;
        if matches!(
            key,
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown
        ) {
            let delta = if matches!(key, Key::PageUp | Key::PageDown) {
                count * self.input.page
            } else {
                count
            };
            let row = if matches!(key, Key::ArrowUp | Key::PageUp) {
                self.row.saturating_sub(delta)
            } else {
                (self.row + delta).min(self.a.rows.len() - 1)
            };
            self.select(
                row,
                if shift {
                    Modifiers::SHIFT
                } else {
                    Modifiers::NONE
                },
            );
        } else {
            self.col = match key {
                Key::ArrowLeft => before.saturating_sub(count),
                Key::ArrowRight => (before + count).min(last),
                Key::Home => 0,
                Key::End => last,
                _ => return,
            };
            if shift {
                let anchor = *self.input.column_anchor.get_or_insert(before);
                self.mask.clear();
                self.range = Some((anchor.min(self.col), anchor.max(self.col)));
            } else {
                self.input.column_anchor = None;
                self.range = None;
                self.mask.clear()
            }
        }
        self.reveal = true;
    }
    fn digit(&mut self, digit: usize) {
        self.input.count = (self.input.count * 10 + digit).min(9999)
    }
    fn text_input(&mut self, ctx: &Context, t: &str) -> Result<()> {
        if self.tab != Tab::Alignment {
            return Ok(());
        }
        for c in t.bytes().map(|b| b.to_ascii_uppercase()) {
            if c.is_ascii_digit() {
                self.digit((c - b'0') as usize);
                continue;
            }
            let key = match c {
                b'+' => Some((Key::Plus, false)),
                b'-' => Some((Key::Minus, false)),
                b'_' => Some((Key::Minus, true)),
                b'<' => Some((Key::Comma, true)),
                b'>' => Some((Key::Period, true)),
                b'[' => Some((Key::OpenBracket, false)),
                b']' => Some((Key::CloseBracket, false)),
                _ => None,
            };
            if let Some((key, shift)) = key {
                if let Some(a) = self.prefs.keys.action(
                    key,
                    Modifiers {
                        shift,
                        ..Default::default()
                    },
                ) {
                    self.act(ctx, a)?
                }
            } else if c == b' ' {
                self.space(ctx)?
            } else if self.overwrite && (c.is_ascii_uppercase() || matches!(c, b'*' | b'?')) {
                self.act(ctx, Action::Replace(self.dna().map(c)))?
            }
        }
        Ok(())
    }
    fn space(&mut self, ctx: &Context) -> Result<()> {
        self.act(
            ctx,
            if self.dna() == Dna::Off {
                Action::Gap
            } else {
                Action::Replace(b'N')
            },
        )
    }
    fn key_input(&mut self, ctx: &Context, key: Key, m: Modifiers, typing: bool) -> Result<bool> {
        if let Some(action) = self.prefs.keys.action(key, m)
            && (self.tab == Tab::Alignment
                || !matches!(
                    action,
                    Action::Back
                        | Action::Gap
                        | Action::OtherBack
                        | Action::OtherGap
                        | Action::Up
                        | Action::Down
                        | Action::Rename
                        | Action::Typing
                        | Action::Organize
                        | Action::Scroll(_)
                        | Action::Duplicate
                        | Action::Reference
                        | Action::SelectAll
                        | Action::Copy
                        | Action::Find
                        | Action::Again(_)
                        | Action::Jump
                ))
            && (!typing
                || (m.command
                    && matches!(
                        action,
                        Action::Find
                            | Action::Again(_)
                            | Action::Jump
                            | Action::Cycle(_)
                            | Action::CloseTab
                            | Action::Save
                            | Action::SaveAs
                            | Action::Quit
                            | Action::Open
                            | Action::NewDocument
                            | Action::Settings(_)
                    )))
        {
            self.act(ctx, action)?;
            return Ok(true);
        }
        if typing || m.command || m.ctrl || m.alt {
            return Ok(false);
        }
        if key == Key::Escape {
            self.escape(ctx)?;
            return Ok(true);
        }
        if self.tab != Tab::Alignment {
            return Ok(false);
        }
        match key {
            Key::ArrowLeft
            | Key::ArrowRight
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::PageUp
            | Key::PageDown
            | Key::Home
            | Key::End => self.move_cursor(key, m.shift),
            Key::Space => self.space(ctx)?,
            Key::Delete | Key::Backspace => self.act(ctx, Action::Back)?,
            k if !m.shift && k.name().len() == 1 && k.name().as_bytes()[0].is_ascii_digit() => {
                self.digit((k.name().as_bytes()[0] - b'0') as usize)
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn keyboard(&mut self, ctx: &Context) {
        if self.dialog.is_some() || Popup::is_any_open(ctx) {
            return;
        }
        let focused = ctx.wants_keyboard_input();
        let events = ctx.input(|i| i.events.clone());
        let mut events = events.iter().peekable();
        while let Some(event) = events.next() {
            if self.dialog.is_some()
                || self.close_tab
                || self.created.is_some()
                || self.input.cycle != 0
            {
                break;
            }
            let typing = focused || self.focus_search;
            let result = match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if self.busy() && !modifiers.command {
                        continue;
                    }
                    let result = self.key_input(ctx, *key, *modifiers, typing);
                    // winit emits a logical key followed by its text. Consume that text only once.
                    if !matches!(result, Ok(false))
                        && !modifiers.command
                        && let Some(Event::Text(t)) = events.peek()
                        && (t.eq_ignore_ascii_case(key.symbol_or_name())
                            || matches!(
                                (key, t.as_str()),
                                (Key::Space, " ")
                                    | (Key::Minus, "-" | "_")
                                    | (Key::Equals, "+")
                                    | (Key::Comma, "<")
                                    | (Key::Period, ">")
                                    | (Key::OpenBracket, "{")
                                    | (Key::CloseBracket, "}")
                            ))
                    {
                        events.next();
                    }
                    result.map(|_| ())
                }
                Event::Paste(t) if !typing && !self.busy() && self.tab == Tab::Alignment => {
                    self.paste(t)
                }
                Event::Copy if !typing => self.act(ctx, Action::Copy),
                Event::Text(t) if !typing && !self.busy() => self.text_input(ctx, t),
                Event::PointerButton { pressed: true, .. } | Event::WindowFocused(false) => {
                    self.input.count = 0;
                    Ok(())
                }
                _ => continue,
            };
            if let Err(e) = result {
                self.message(e, true);
                break;
            }
        }
    }
}
