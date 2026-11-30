#[derive(Debug, Clone, Copy)]
pub struct GiB(pub f64);

impl GiB {
    pub fn to_f64(&self) -> f64 {
        self.0
    }
}

impl std::ops::Div<f64> for GiB {
    type Output = f64;
    fn div(self, rhs: f64) -> Self::Output {
        self.0 / rhs
    }
}

impl std::ops::Div<GiB> for f64 {
    type Output = f64;
    fn div(self, rhs: GiB) -> Self::Output {
        //println!("self {self} rhs: {:?}", rhs);
        self / rhs.0 
    }
}

impl std::cmp::PartialEq<f64> for GiB {
    fn eq(&self, other: &f64) -> bool {
        self.0 == *other
    }
}

impl std::cmp::PartialEq<GiB> for f64 {
    fn eq(&self, other: &GiB) -> bool {
        *self == other.0
    }
}

impl std::cmp::PartialOrd<f64> for GiB {
    fn partial_cmp(&self, other: &f64) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(other)
    }
}

impl std::cmp::PartialOrd<GiB> for f64 {
    fn partial_cmp(&self, other: &GiB) -> Option<std::cmp::Ordering> {
        self.partial_cmp(&other.0)
    }
}

impl std::ops::Mul<f64> for GiB {
    type Output = GiB;
    fn mul(self, rhs: f64) -> Self::Output {
        Self(self.0 * rhs)
    }
}

impl std::ops::Mul<GiB> for f64 {
    type Output = GiB;
    fn mul(self, rhs: GiB) -> Self::Output {
        rhs.mul(self)
    }
}