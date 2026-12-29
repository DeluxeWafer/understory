//! Where the sun is. It stands still for now.

/// Towards the sun, 1 long. Must match `TO_SUN` in shared.wgsl.
pub const TO_SUN: [f32; 3] = [0.6396, 0.5330, 0.5543];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_the_same_as_in_the_shader() {
        let [x, y, z] = TO_SUN;
        let line = format!("const TO_SUN = vec3f({x:.4}, {y:.4}, {z:.4});");
        assert!(include_str!("shared.wgsl").contains(&line), "{line}");
    }
}
