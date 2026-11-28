use crate::{
    document,
    fields::{Media, QuestionFields, input},
};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
    PromptLevel, Render, StatefulInteractiveElement, Styled, Window, actions, div, px,
};
use gpui_component::{
    ActiveTheme, Disableable, Selectable, Sizable, StyledExt,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use quiz_format::{Question, Quiz};
use rfd::AsyncFileDialog;
use std::path::{Path, PathBuf};

actions!(quiz_author, [NewQuiz, OpenQuiz, SaveQuiz, SaveQuizAs]);

enum Dialog {
    New,
    Open,
    SaveAs,
    Media(Media),
    Close,
}

pub struct Editor {
    quiz: Quiz,
    saved: Quiz,
    path: Option<PathBuf>,
    name: Entity<InputState>,
    focus: FocusHandle,
    selected: Option<usize>,
    fields: Option<QuestionFields>,
    pending: bool,
    error: Option<String>,
}

impl Editor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        Self {
            quiz: Quiz::default(),
            saved: Quiz::default(),
            path: None,
            name: input("", "Enter a quiz name", 1, window, cx),
            focus,
            selected: None,
            fields: None,
            pending: false,
            error: None,
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        if self.name.read(cx).value().as_str() != self.saved.name
            || self.quiz.questions.len() != self.saved.questions.len()
        {
            return true;
        }
        self.quiz
            .questions
            .iter()
            .zip(&self.saved.questions)
            .enumerate()
            .any(|(index, (question, saved))| {
                if self.selected == Some(index)
                    && let Some(fields) = &self.fields
                {
                    return fields.read(cx) != *saved;
                }
                question != saved
            })
    }

    fn commit_question(&mut self, cx: &App) {
        if let (Some(index), Some(fields)) = (self.selected, &self.fields) {
            self.quiz.questions[index] = fields.read(cx);
        }
    }

    fn select(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = index;
        self.fields =
            index.map(|index| QuestionFields::new(&self.quiz.questions[index], window, cx));
        cx.notify();
    }

    fn load(
        &mut self,
        quiz: Quiz,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name = input(&quiz.name, "Enter a quiz name", 1, window, cx);
        self.saved = quiz.clone();
        self.quiz = quiz;
        self.path = path;
        self.select((!self.quiz.questions.is_empty()).then_some(0), window, cx);
    }

    fn save(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_question(cx);
        self.quiz.name = self.name.read(cx).value().to_string();
        match document::save(self.quiz.clone(), self.path.as_deref(), &path) {
            Ok(quiz) => {
                self.saved = quiz.clone();
                self.quiz = quiz;
                self.path = Some(path);
                if let (Some(index), Some(fields)) = (self.selected, &self.fields) {
                    let question = &self.quiz.questions[index];
                    for (media, value) in [
                        (Media::Image, &question.image),
                        (Media::QuestionSound, &question.question_sound),
                        (Media::CorrectSound, &question.correct_sound),
                    ] {
                        let value = value.as_deref().unwrap_or_default();
                        let field = fields.media(media);
                        if field.read(cx).value().as_str() != value {
                            field.update(cx, |state, cx| {
                                state.set_value(value.to_owned(), window, cx)
                            });
                        }
                    }
                }
                self.error = None;
            }
            Err(error) => self.error = Some(format!("{error:#}")),
        }
        cx.notify();
    }

    fn save_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        if let Some(path) = self.path.clone() {
            self.save(path, window, cx);
        } else {
            self.dialog(Dialog::SaveAs, window, cx);
        }
    }

    pub fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.pending {
            return false;
        }
        if self.dirty(cx) {
            self.dialog(Dialog::Close, window, cx);
            return false;
        }
        true
    }

    fn dialog(&mut self, command: Dialog, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.pending = true;
        cx.notify();

        let confirm = (matches!(command, Dialog::New | Dialog::Open | Dialog::Close)
            && self.dirty(cx))
        .then(|| {
            window.prompt(
                PromptLevel::Warning,
                "Discard unsaved changes?",
                Some("Save the current quiz first to keep your edits."),
                &["Keep editing", "Discard changes"],
                cx,
            )
        });
        let mut picker = AsyncFileDialog::new().set_parent(window);
        if let Some(directory) = self.path.as_deref().and_then(Path::parent) {
            picker = picker.set_directory(directory);
        }
        cx.spawn_in(window, async move |editor, cx| {
            if let Some(confirm) = confirm
                && confirm.await.ok() != Some(1)
            {
                let _ = cx.update(|_, cx| {
                    editor.update(cx, |editor, cx| {
                        editor.pending = false;
                        cx.notify();
                    })
                });
                return;
            }
            let chosen = match command {
                Dialog::Open => picker.add_filter("Quiz", &["json"]).pick_file().await,
                Dialog::SaveAs => {
                    picker
                        .add_filter("Quiz", &["json"])
                        .set_file_name("quiz.json")
                        .save_file()
                        .await
                }
                Dialog::Media(media) => {
                    picker
                        .add_filter(media.title(), media.extensions())
                        .pick_file()
                        .await
                }
                Dialog::New | Dialog::Close => None,
            };
            let path = chosen.map(|file| file.path().to_owned());
            let _ = cx.update(|window, cx| {
                editor.update(cx, |editor, cx| {
                    editor.pending = false;
                    match (command, path) {
                        (Dialog::New, _) => {
                            editor.error = None;
                            editor.load(Quiz::default(), None, window, cx);
                        }
                        (Dialog::Open, Some(path)) => match document::open(&path) {
                            Ok(quiz) => {
                                editor.error = None;
                                editor.load(quiz, Some(path), window, cx);
                            }
                            Err(error) => editor.error = Some(format!("{error:#}")),
                        },
                        (Dialog::SaveAs, Some(path)) => editor.save(path, window, cx),
                        (Dialog::Media(media), Some(path)) => {
                            let directory = editor.path.as_deref().and_then(Path::parent);
                            match document::media_reference(&path, directory) {
                                Ok(value) => {
                                    if let Some(fields) = &editor.fields {
                                        fields.media(media).update(cx, |state, cx| {
                                            state.set_value(value, window, cx);
                                        });
                                    }
                                    editor.error = None;
                                }
                                Err(error) => editor.error = Some(format!("{error:#}")),
                            }
                        }
                        (Dialog::Close, _) => window.remove_window(),
                        _ => {}
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }

    fn add_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_question(cx);
        let index = self.quiz.questions.len();
        self.quiz.questions.push(Question::default());
        self.select(Some(index), window, cx);
        if let Some(fields) = &self.fields {
            fields.text.read(cx).focus_handle(cx).focus(window);
        }
    }

    fn move_question(&mut self, offset: isize, cx: &mut Context<Self>) {
        if let Some(from) = self.selected
            && let Some(to) = from.checked_add_signed(offset)
            && to < self.quiz.questions.len()
        {
            self.commit_question(cx);
            self.quiz.questions.swap(from, to);
            self.selected = Some(to);
            cx.notify();
        }
    }

    fn remove_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.selected {
            self.quiz.questions.remove(index);
            let next = self
                .quiz
                .questions
                .len()
                .checked_sub(1)
                .map(|last| index.min(last));
            self.select(next, window, cx);
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let dirty = self.dirty(cx);
        let status = match (&self.path, dirty) {
            (Some(path), true) => format!("Unsaved changes · {}", path.display()),
            (Some(path), false) => format!("Saved · {}", path.display()),
            (None, true) => "Unsaved quiz".to_owned(),
            (None, false) => "New quiz".to_owned(),
        };
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &NewQuiz, window, cx| {
                this.dialog(Dialog::New, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenQuiz, window, cx| {
                this.dialog(Dialog::Open, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveQuiz, window, cx| {
                this.save_current(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveQuizAs, window, cx| {
                this.dialog(Dialog::SaveAs, window, cx);
            }))
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.toolbar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.question_list(cx))
                    .child(self.question_editor(cx)),
            )
            .child(
                v_flex()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .px_5()
                    .py_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(div().truncate().child(status))
                    .children(
                        self.error
                            .as_ref()
                            .map(|error| div().text_color(cx.theme().danger).child(error.clone())),
                    ),
            )
    }
}

impl Editor {
    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .justify_between()
            .flex_shrink_0()
            .gap_4()
            .px_5()
            .py_4()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_sm()
                            .font_semibold()
                            .child("Quiz name"),
                    )
                    .child(Input::new(&self.name).disabled(self.pending)),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_2()
                    .child(
                        Button::new("new")
                            .label("New")
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dialog(Dialog::New, window, cx);
                            })),
                    )
                    .child(
                        Button::new("open")
                            .label("Open…")
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dialog(Dialog::Open, window, cx);
                            })),
                    )
                    .child(
                        Button::new("save-as")
                            .label("Save As…")
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dialog(Dialog::SaveAs, window, cx);
                            })),
                    )
                    .child(
                        Button::new("save")
                            .label("Save")
                            .primary()
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_current(window, cx);
                            })),
                    ),
            )
    }

    fn question_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .quiz
            .questions
            .iter()
            .enumerate()
            .map(|(index, question)| {
                let text = if self.selected == Some(index)
                    && let Some(fields) = &self.fields
                {
                    fields.text.read(cx).value().to_string()
                } else {
                    question.text.clone()
                };
                let preview = text.lines().find(|line| !line.trim().is_empty());
                Button::new(("question", index))
                    .ghost()
                    .selected(self.selected == Some(index))
                    .w_full()
                    .flex_shrink_0()
                    .justify_start()
                    .disabled(self.pending)
                    .child(div().flex_shrink_0().w_6().child(format!("{}", index + 1)))
                    .child(
                        div().min_w_0().truncate().child(
                            preview
                                .map(str::trim)
                                .unwrap_or("Untitled question")
                                .to_owned(),
                        ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.selected != Some(index) {
                            this.commit_question(cx);
                            this.select(Some(index), window, cx);
                        }
                    }))
            })
            .collect();
        v_flex()
            .h_full()
            .w(px(250.))
            .flex_shrink_0()
            .gap_2()
            .p_3()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .justify_between()
                    .flex_shrink_0()
                    .px_1()
                    .child(div().font_semibold().child("Questions"))
                    .child(
                        Button::new("add-question")
                            .small()
                            .label("Add question")
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_question(window, cx);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("question-list")
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .overflow_y_scroll()
                    .children(rows),
            )
    }

    fn question_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = v_flex()
            .id("question-editor")
            .size_full()
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .px_6()
            .py_5()
            .gap_5();
        let (Some(index), Some(fields)) = (self.selected, &self.fields) else {
            return panel
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Add a question to start building your quiz.");
        };
        panel
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .child(format!("Question {}", index + 1)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("move-up")
                                    .small()
                                    .label("Move up")
                                    .disabled(self.pending || index == 0)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.move_question(-1, cx)),
                                    ),
                            )
                            .child(
                                Button::new("move-down")
                                    .small()
                                    .label("Move down")
                                    .disabled(
                                        self.pending || index + 1 == self.quiz.questions.len(),
                                    )
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.move_question(1, cx)),
                                    ),
                            )
                            .child(
                                Button::new("remove")
                                    .small()
                                    .label("Remove")
                                    .disabled(self.pending)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.remove_question(window, cx);
                                    })),
                            ),
                    ),
            )
            .child(labeled(
                "Question text",
                Input::new(&fields.text).disabled(self.pending),
            ))
            .child(labeled(
                "Correct answer",
                Input::new(&fields.answer).disabled(self.pending),
            ))
            .child(
                v_flex()
                    .gap_3()
                    .pt_4()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(div().font_semibold().child("Media"))
                    .child(self.media_field(fields, Media::Image, cx))
                    .child(
                        Checkbox::new("zoom")
                            .label("Zoom out from the image when the question starts")
                            .checked(fields.zoom.unwrap_or(false))
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, checked, _, cx| {
                                if let Some(fields) = &mut this.fields {
                                    fields.zoom = Some(*checked);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(self.media_field(fields, Media::QuestionSound, cx))
                    .child(self.media_field(fields, Media::CorrectSound, cx)),
            )
    }

    fn media_field(
        &self,
        fields: &QuestionFields,
        media: Media,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        labeled(
            media.title(),
            h_flex()
                .gap_2()
                .child(
                    Input::new(fields.media(media))
                        .cleanable(true)
                        .disabled(self.pending),
                )
                .child(
                    Button::new(media.title())
                        .label("Browse…")
                        .disabled(self.pending)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.dialog(Dialog::Media(media), window, cx);
                        })),
                ),
        )
    }
}

fn labeled(label: &'static str, content: impl IntoElement) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(div().text_sm().font_semibold().child(label))
        .child(content)
}
