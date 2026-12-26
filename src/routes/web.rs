use laravel::prelude::*;

use crate::http::handlers::screenings;

pub fn routes(route: &mut Router) {
    route.get("/", screenings::index);
    route.post("/screenings", screenings::store);

    route.fallback(async || laravel::abort(404));
}
