use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Quiz {
    #[serde(rename = "Name")]
    pub name: String,
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Question {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shall_zoom: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correct_sound: Option<String>,
    pub text: String,
    pub answer: String,
}
