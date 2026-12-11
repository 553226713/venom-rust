use super::*;

#[test]
fn chinese_templates_preserve_arguments_and_user_text() {
    fn fields(source: &str) -> Vec<&str> {
        let mut fields: Vec<_> = source
            .split('{')
            .skip(1)
            .filter_map(|field| field.split_once('}').map(|(name, _)| name))
            .collect();
        fields.sort_unstable();
        fields
    }

    for (source, translation) in ZH_CN.iter() {
        assert_eq!(fields(source), fields(translation), "{source}");
    }
    let prior = language();
    set_language(Language::ZhCn);
    let translated = message("Opened {project}", &[("project", &"展厅 {project}")]);
    let fallback = tr("An untranslated diagnostic");
    set_language(prior);
    assert_eq!(translated, "已打开 展厅 {project}");
    assert_eq!(fallback, "An untranslated diagnostic");
}
