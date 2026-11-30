#[derive(Debug, Clone, Copy)]
pub struct Percentage(pub f64);

impl Percentage {
    pub fn to_plot_points(p: &(Percentage, f64)) -> [f64; 2] {
        //[p.0.0, p.1]
        [p.1, p.0.0]
    }
}