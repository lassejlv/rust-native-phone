/// Express weighted widths relative to the widest child, keeping multipliers at most one.
pub(crate) fn relative<T>(children: impl IntoIterator<Item = (T, f32)>) -> Vec<(T, f64)> {
    let mut widths: Vec<_> = children
        .into_iter()
        .map(|(view, weight)| (view, f64::from(weight)))
        .collect();
    if let Some((index, &(_, largest))) = widths
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
    {
        widths.swap(0, index);
        for (_, weight) in &mut widths {
            *weight /= largest;
        }
    }
    widths
}
