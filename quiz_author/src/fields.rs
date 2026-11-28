use gpui::{App, AppContext, Context, Entity, SharedString, Window};
use gpui_component::input::{InputEvent, InputState};
use quiz_format::Question;

#[derive(Clone, Copy)]
pub enum Media {
    Image,
    QuestionSound,
    CorrectSound,
}

impl Media {
    pub fn title(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::QuestionSound => "Question sound",
            Self::CorrectSound => "Correct-answer sound",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Image => &["png", "jpg", "jpeg", "gif", "webp", "bmp"],
            Self::QuestionSound | Self::CorrectSound => &["wav", "mp3", "ogg", "flac"],
        }
    }
}

pub struct QuestionFields {
    pub text: Entity<InputState>,
    pub answer: Entity<InputState>,
    pub zoom: Option<bool>,
    image: Entity<InputState>,
    question_sound: Entity<InputState>,
    correct_sound: Entity<InputState>,
}

impl QuestionFields {
    pub fn new<T: 'static>(question: &Question, window: &mut Window, cx: &mut Context<T>) -> Self {
        Self {
            text: input(&question.text, "Enter the question", 3, window, cx),
            answer: input(&question.answer, "Enter the correct answer", 2, window, cx),
            zoom: question.shall_zoom,
            image: input(
                question.image.as_deref().unwrap_or_default(),
                "Optional image path",
                1,
                window,
                cx,
            ),
            question_sound: input(
                question.question_sound.as_deref().unwrap_or_default(),
                "Optional audio path",
                1,
                window,
                cx,
            ),
            correct_sound: input(
                question.correct_sound.as_deref().unwrap_or_default(),
                "Optional audio path",
                1,
                window,
                cx,
            ),
        }
    }

    pub fn media(&self, media: Media) -> &Entity<InputState> {
        match media {
            Media::Image => &self.image,
            Media::QuestionSound => &self.question_sound,
            Media::CorrectSound => &self.correct_sound,
        }
    }

    pub fn read(&self, cx: &App) -> Question {
        let optional = |field: &Entity<InputState>| {
            let value = field.read(cx).value();
            (!value.is_empty()).then(|| value.to_string())
        };
        Question {
            text: self.text.read(cx).value().to_string(),
            answer: self.answer.read(cx).value().to_string(),
            image: optional(&self.image),
            question_sound: optional(&self.question_sound),
            correct_sound: optional(&self.correct_sound),
            shall_zoom: self.zoom,
        }
    }
}

pub fn input<T: 'static>(
    value: &str,
    placeholder: &'static str,
    rows: usize,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Entity<InputState> {
    let value = SharedString::from(value.to_owned());
    let state = cx.new(|cx| {
        let input = InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value);
        if rows > 1 {
            input.multi_line(true).rows(rows)
        } else {
            input
        }
    });
    cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Change) {
            cx.notify();
        }
    })
    .detach();
    state
}
