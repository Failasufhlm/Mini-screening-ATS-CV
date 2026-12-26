use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Screening {
    pub id: i64,
    pub candidate_name: String,
    pub job_title: String,
    pub score: i64,
    pub verdict: String,
    pub fit: bool,
    pub requirements_json: String,
    pub result_json: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
