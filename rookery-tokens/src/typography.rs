pub const FAMILY: &str = "Sora";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,
    pub letter_spacing: f32,
}

pub mod text {
    use super::TypeStyle;

    pub const BRAND_LARGE: TypeStyle = new(128.0, 400, 1.0, -10.24);
    pub const BRAND_MEDIUM: TypeStyle = new(48.0, 400, 1.05, -3.84);
    pub const BRAND_SMALL: TypeStyle = new(18.0, 400, 1.1, -1.44);
    pub const TITLE_LARGE: TypeStyle = new(32.0, 400, 1.2, -1.6);
    pub const TITLE_MEDIUM: TypeStyle = new(20.0, 400, 1.3, -0.8);
    pub const TITLE_SMALL: TypeStyle = new(15.0, 600, 1.333, -0.3);
    pub const BODY_LARGE: TypeStyle = new(15.0, 400, 1.6, -0.15);
    pub const BODY_MEDIUM: TypeStyle = new(13.0, 400, 1.385, -0.13);
    pub const LABEL_MEDIUM: TypeStyle = new(13.0, 600, 1.385, -0.13);
    pub const LABEL_SMALL: TypeStyle = new(12.0, 400, 1.333, 0.0);

    const fn new(size: f32, weight: u16, line_height: f32, letter_spacing: f32) -> TypeStyle {
        TypeStyle {
            size,
            weight,
            line_height,
            letter_spacing,
        }
    }
}
