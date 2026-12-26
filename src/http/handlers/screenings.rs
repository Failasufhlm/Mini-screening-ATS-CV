use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Valid, invalid};
use laravel::view::View;
use serde::{Deserialize, Serialize};

use crate::analysis::{self, AnalyzeRequest};
use crate::models::Screening;

/// The company's requirements, remembered from the last screening to prefill the form.
#[derive(Serialize, Deserialize, Default)]
struct Requirements {
    job_title: String,
    keywords: String,
    min_education: String,
    min_years: String,
    min_gpa: String,
    pass_score: String,
}

#[derive(Serialize)]
struct Row {
    id: i64,
    candidate_name: String,
    job_title: String,
    score: i64,
    verdict: String,
    fit: bool,
    created_at: String,
    gpa_text: String,
    result: serde_json::Value,
}

pub async fn index() -> laravel::Result<View> {
    let items = Screening::query()
        .order_by(Screening::id.desc())
        .limit(30)
        .get()
        .await?;

    let req: Requirements = items
        .first()
        .and_then(|s| serde_json::from_str(&s.requirements_json).ok())
        .unwrap_or_else(|| Requirements {
            pass_score: "70".to_string(),
            ..Default::default()
        });

    let rows: Vec<Row> = items
        .iter()
        .map(|s| {
            let result: serde_json::Value =
                serde_json::from_str(&s.result_json).unwrap_or(serde_json::Value::Null);
            let gpa_text = result
                .get("gpa")
                .and_then(|g| g.as_f64())
                .map(|g| format!("{:.2}", g))
                .unwrap_or_else(|| "-".to_string());
            Row {
                id: s.id,
                candidate_name: s.candidate_name.clone(),
                job_title: s.job_title.clone(),
                score: s.score,
                verdict: s.verdict.clone(),
                fit: s.fit,
                created_at: s.created_at.format("%d %b %Y %H:%M"),
                gpa_text,
                result,
            }
        })
        .collect();

    Ok(view("screenings.index", data! { rows, req }))
}

#[laravel::input]
#[validate(anyone)]
pub struct ScreenCv {
    #[validate(required, max_length(120))]
    job_title: String,
    #[validate(required)]
    keywords: String,
    #[validate(one_of("SMA", "D3", "S1", "S2", "S3"))]
    min_education: Option<String>,
    #[validate(min_value(0), max_value(50))]
    min_years: Option<f32>,
    #[validate(min_value(0), max_value(4))]
    min_gpa: Option<f32>,
    #[validate(min_value(1), max_value(100))]
    pass_score: Option<u32>,
    #[validate(required, mimes("pdf"), max_kilobytes(5120))]
    cv_file: UploadedFile,
}

pub async fn store(Valid(form): Valid<ScreenCv>) -> laravel::Result<Redirect> {
    let file_name = form.cv_file.client_name().to_string();
    let bytes = form.cv_file.bytes().await?;

    // PDF parsing is CPU work, so it runs on the blocking thread pool.
    let text = match tokio::task::spawn_blocking(move || pdf_extract::extract_text_from_mem(&bytes)).await {
        Ok(Ok(text)) => text,
        _ => invalid!(cv_file => "PDF tidak dapat dibaca."),
    };
    if text.trim().is_empty() {
        invalid!(cv_file => "PDF tidak berisi teks (mungkin hasil scan/gambar).");
    }

    let keywords: Vec<String> = form
        .keywords
        .split(',')
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();

    let result = analysis::analyze(&AnalyzeRequest {
        cv_text: text,
        keywords,
        min_years: form.min_years,
        min_education: form.min_education.clone(),
        min_gpa: form.min_gpa,
        pass_score: form.pass_score,
    });

    let requirements = Requirements {
        job_title: form.job_title.clone(),
        keywords: form.keywords.clone(),
        min_education: form.min_education.clone().unwrap_or_default(),
        min_years: form.min_years.map(|v| v.to_string()).unwrap_or_default(),
        min_gpa: form.min_gpa.map(|v| v.to_string()).unwrap_or_default(),
        pass_score: form.pass_score.map(|v| v.to_string()).unwrap_or_default(),
    };
    let requirements_json = serde_json::to_string(&requirements).unwrap_or_default();
    let result_json = serde_json::to_string(&result).unwrap_or_default();

    let candidate_name = if result.name.is_empty() {
        file_name.trim_end_matches(".pdf").to_string()
    } else {
        result.name.clone()
    };

    create!(Screening {
        candidate_name: &candidate_name,
        job_title: &form.job_title,
        score: result.score as i64,
        verdict: &result.verdict,
        fit: result.fit,
        requirements_json: &requirements_json,
        result_json: &result_json,
    })
    .await?;

    Ok(Redirect::to("/"))
}
