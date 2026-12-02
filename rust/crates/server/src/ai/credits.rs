pub const INTERNAL_CREDITS_PER_DISPLAY_CREDIT: i64 = 1_000_000;

pub fn to_display_credits(internal_credits: i64) -> f64 {
    internal_credits as f64 / INTERNAL_CREDITS_PER_DISPLAY_CREDIT as f64
}

#[cfg(test)]
mod tests {
    use super::to_display_credits;

    #[test]
    fn one_display_credit_is_a_million_internal() {
        assert_eq!(to_display_credits(1_000_000), 1.0);
    }

    #[test]
    fn sub_credit_amounts_scale_linearly() {
        assert_eq!(to_display_credits(500_000), 0.5);
        assert_eq!(to_display_credits(1), 0.000_001);
    }

    #[test]
    fn zero_internal_is_zero_display() {
        assert_eq!(to_display_credits(0), 0.0);
    }
}
