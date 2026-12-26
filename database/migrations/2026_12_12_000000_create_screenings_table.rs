use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("screenings", |table| {
            table.id();
            table.string("candidate_name");
            table.string("job_title");
            table.big_integer("score");
            table.string("verdict");
            table.boolean("fit");
            table.text("requirements_json");
            table.text("result_json");
            table.timestamps();
        })
        .await
}
