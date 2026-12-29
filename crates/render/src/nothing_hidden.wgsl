// Instead of hidden.wgsl: for what is drawn first, and for shadows.
fn is_hidden(middle: vec3f, reach: vec3f) -> bool {
    return false;
}

// Metres. Only what is closer gets drawn.
override near_end: f32 = 1e9;

fn has_turn(away: f32) -> bool {
    return away < near_end;
}

fn may_have_turn(nearest: f32, furthest: f32) -> bool {
    return nearest < near_end;
}
