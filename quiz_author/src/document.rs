use anyhow::{Context, Result};
use quiz_format::Quiz;
use std::{
    fs::File,
    io::{BufReader, Write},
    path::Path,
};

pub fn open(path: &Path) -> Result<Quiz> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    serde_json::from_reader(BufReader::new(file))
        .with_context(|| format!("Read quiz from {}", path.display()))
}

pub fn save(mut quiz: Quiz, previous_path: Option<&Path>, path: &Path) -> Result<Quiz> {
    let directory = path.parent().context("The quiz needs a folder")?;
    let previous_directory = previous_path.and_then(Path::parent);
    for question in &mut quiz.questions {
        for media in [
            &mut question.image,
            &mut question.question_sound,
            &mut question.correct_sound,
        ]
        .into_iter()
        .flatten()
        {
            let media_path = Path::new(media);
            if media_path.is_absolute() {
                *media = media_reference(media_path, Some(directory))?;
            } else if let Some(previous) = previous_directory.filter(|old| *old != directory) {
                *media = media_reference(&previous.join(media_path), Some(directory))?;
            }
        }
    }

    // Write beside the destination so a failed save cannot truncate the existing quiz.
    let write_quiz = || -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, &quiz)?;
        file.write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    };
    write_quiz().with_context(|| format!("Save {}", path.display()))?;
    Ok(quiz)
}

pub fn media_reference(path: &Path, directory: Option<&Path>) -> Result<String> {
    let relative = directory
        .filter(|base| base.components().next() == path.components().next())
        .and_then(|base| pathdiff::diff_paths(path, base));
    let reference = relative.as_deref().unwrap_or(path);
    let value = reference
        .to_str()
        .with_context(|| format!("The media path is not valid Unicode: {}", path.display()))?;
    if cfg!(windows) && relative.is_some() {
        return Ok(value.replace('\\', "/"));
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_saves_the_game_show_quiz_in_another_folder() -> Result<()> {
        let root = tempfile::tempdir()?;
        let source_directory = root.path().join("source");
        let output_directory = root.path().join("output");
        std::fs::create_dir(&source_directory)?;
        std::fs::create_dir(&output_directory)?;
        let source = source_directory.join("original.json");
        std::fs::write(
            &source,
            include_str!("../../game_show_pi/question_def/aw_quiz.json"),
        )?;
        let output = output_directory.join("edited.json");
        let mut quiz = open(&source)?;
        assert_eq!(quiz.name, "AW November 7");
        quiz.name = "Edited quiz".into();
        quiz.questions[0].answer = "New answer\nSecond line".into();

        let saved = save(quiz, Some(&source), &output)?;
        assert_eq!(open(&output)?, saved);
        assert_eq!(
            saved.questions[0].image.as_deref(),
            Some("../source/image1.png")
        );
        assert_eq!(saved.questions[0].shall_zoom, Some(true));
        assert_eq!(
            saved.questions[3].question_sound.as_deref(),
            Some("../source/song1.mp3")
        );
        assert_eq!(
            saved.questions[4].correct_sound.as_deref(),
            Some("../source/ode_to_joy.wav")
        );
        assert_eq!(saved.questions[0].answer, "New answer\nSecond line");
        assert_eq!(open(&source)?.name, "AW November 7");
        let json: serde_json::Value = serde_json::from_reader(File::open(output)?)?;
        assert_eq!(json["Name"], "Edited quiz");
        assert!(json["questions"][2].get("image").is_none());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn media_on_another_volume_keeps_its_absolute_path() -> Result<()> {
        let path = Path::new(r"D:\sound.wav");
        assert_eq!(
            media_reference(path, Some(Path::new(r"C:\quizzes")))?,
            r"D:\sound.wav"
        );
        Ok(())
    }
}
