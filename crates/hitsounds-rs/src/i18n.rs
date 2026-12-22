//! Interface translations (D-150, D-151): the six shipped locales, Windows language
//! detection, and the embedded Fluent catalogs behind [`t`], [`tf`] and [`t_en`].
//!
//! The `.ftl` files are compiled into the binary (D-151), so the portable archive stays
//! flat (D-84, D-85) and a missing file can never break the interface.
//!
//! Lookups are built for the 144 Hz frame budget: the active [`Catalog`] sits behind a
//! global `RwLock` with an atomic epoch, each thread caches its own `Arc` of it, and
//! messages without arguments are formatted once when the locale activates. [`t`] is an
//! atomic load plus a hash lookup; only [`tf`] runs Fluent, for messages with arguments.

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use fluent_syntax::ast;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock, RwLock};
use unic_langid::LanguageIdentifier;

/// A shipped interface language (D-150). English is the source and the fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locale {
    En,
    Ja,
    ZhCn,
    Ko,
    Ru,
    Es,
}

/// Face indices inside `NotoSansCJK-Regular.ttc` (D-152). Read from the font's own
/// name table with `ttf-parser`; `tests::cjk_faces_are_the_named_regions` checks them.
pub const CJK_FACE_JP: u32 = 0;
pub const CJK_FACE_KR: u32 = 1;
pub const CJK_FACE_SC: u32 = 2;

impl Locale {
    /// In the order the Language picker lists them (D-150).
    pub const ALL: [Self; 6] = [Self::En, Self::Ja, Self::ZhCn, Self::Ko, Self::Ru, Self::Es];

    /// The BCP 47 tag stored in `settings.json` and used to name the `.ftl` file.
    pub fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ja => "ja",
            Self::ZhCn => "zh-CN",
            Self::Ko => "ko",
            Self::Ru => "ru",
            Self::Es => "es",
        }
    }

    /// The language's name in itself, so anyone can find their own (D-150).
    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ja => "日本語",
            Self::ZhCn => "简体中文",
            Self::Ko => "한국어",
            Self::Ru => "Русский",
            Self::Es => "Español",
        }
    }

    /// The language's English name, so an English search finds it (D-153).
    pub fn english_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ja => "Japanese",
            Self::ZhCn => "Simplified Chinese",
            Self::Ko => "Korean",
            Self::Ru => "Russian",
            Self::Es => "Spanish",
        }
    }

    /// The `NotoSansCJK-Regular.ttc` face for this locale (D-152): Japanese forms for
    /// `ja` and every non-CJK locale, so Japanese song titles look right by default.
    pub fn cjk_face(self) -> u32 {
        match self {
            Self::ZhCn => CJK_FACE_SC,
            Self::Ko => CJK_FACE_KR,
            Self::En | Self::Ja | Self::Ru | Self::Es => CJK_FACE_JP,
        }
    }

    /// A stored tag back to its locale. Case-insensitive; `_` reads as `-`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let tag = tag.trim().replace('_', "-");
        Self::ALL
            .into_iter()
            .find(|locale| locale.tag().eq_ignore_ascii_case(&tag))
    }

    /// The closest shipped locale to a Windows locale name such as `ja-JP` (D-150).
    /// Traditional Chinese has no translation yet, so it reads as English rather than
    /// showing Simplified characters to someone who didn't choose them.
    pub fn from_windows_tag(tag: &str) -> Self {
        Self::from_language_tag(tag).unwrap_or(Self::En)
    }

    /// The shipped locale a locale name stands for, or `None` for a language that has
    /// no translation (Traditional Chinese included). English is a locale of its own,
    /// so `en` is `Some`. A list of preferred languages, such as Linux's `LANGUAGE`,
    /// uses this to skip an entry the app can't show and take the next one.
    pub fn from_language_tag(tag: &str) -> Option<Self> {
        let lower = tag.trim().to_ascii_lowercase().replace('_', "-");
        let mut parts = lower.split('-');
        let language = parts.next().unwrap_or_default();
        let rest: Vec<&str> = parts.collect();
        match language {
            "en" => Some(Self::En),
            "ja" => Some(Self::Ja),
            "ko" => Some(Self::Ko),
            "ru" => Some(Self::Ru),
            "es" => Some(Self::Es),
            "zh" => {
                let simplified = rest.contains(&"hans")
                    || (!rest.contains(&"hant")
                        && (rest.is_empty() || rest.contains(&"cn") || rest.contains(&"sg")));
                simplified.then_some(Self::ZhCn)
            }
            _ => None,
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::En => include_str!("../locales/en.ftl"),
            Self::Ja => include_str!("../locales/ja.ftl"),
            Self::ZhCn => include_str!("../locales/zh-CN.ftl"),
            Self::Ko => include_str!("../locales/ko.ftl"),
            Self::Ru => include_str!("../locales/ru.ftl"),
            Self::Es => include_str!("../locales/es.ftl"),
        }
    }

    fn langid(self) -> LanguageIdentifier {
        self.tag().parse().unwrap_or_default()
    }
}

/// The locale the OS display language asks for (D-150), detected once per run.
pub fn system_locale() -> Locale {
    static SYSTEM: OnceLock<Locale> = OnceLock::new();
    *SYSTEM.get_or_init(|| {
        crate::platform::locale_name().map_or(Locale::En, |n| Locale::from_windows_tag(&n))
    })
}

/// The locale to show for the stored `AppSettings.language` (D-150): the stored tag
/// if it is a shipped locale, else the Windows display language.
pub fn resolve_locale(stored: Option<&str>) -> Locale {
    stored
        .and_then(Locale::from_tag)
        .unwrap_or_else(system_locale)
}

type Bundle = FluentBundle<FluentResource>;

/// One locale's messages, with every message that takes no arguments formatted ahead.
pub struct Catalog {
    locale: Locale,
    /// `None` for English, which [`english`] already holds.
    bundle: Option<Bundle>,
    /// Plain messages, already falling back to English per key (D-151).
    plain: HashMap<String, String>,
}

fn bundle(locale: Locale) -> Bundle {
    bundle_from(locale, locale.source())
}

fn bundle_from(locale: Locale, source: &str) -> Bundle {
    let resource = match FluentResource::try_new(source.to_owned()) {
        Ok(resource) => resource,
        // Keep what did parse; the integrity tests forbid parse errors.
        Err((resource, _)) => resource,
    };
    let mut bundle = FluentBundle::new_concurrent(vec![locale.langid()]);
    // D-151: no bidi isolation marks around arguments; egui draws them as tofu.
    bundle.set_use_isolating(false);
    // A duplicate id keeps the first; the tests forbid duplicates.
    let _ = bundle.add_resource(resource);
    bundle
}

/// A message's text without arguments, if it formats cleanly.
fn format_plain(bundle: &Bundle, key: &str) -> Option<String> {
    let pattern = bundle.get_message(key)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, None, &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

/// A message's text with arguments, or `None` if it is missing or fails to format.
fn format_args(bundle: &Bundle, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
    let pattern = bundle.get_message(key)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

/// Every message id a resource defines.
fn message_ids(resource: &FluentResource) -> impl Iterator<Item = &str> {
    resource.entries().filter_map(|entry| match entry {
        ast::Entry::Message(message) => Some(message.id.name),
        _ => None,
    })
}

struct English {
    bundle: Bundle,
    plain: HashMap<String, String>,
}

static ENGLISH: OnceLock<English> = OnceLock::new();

/// The English source catalog, the fallback for every other locale (D-151).
fn english() -> &'static English {
    ENGLISH.get_or_init(|| {
        let bundle = bundle(Locale::En);
        let resource = FluentResource::try_new(Locale::En.source().to_owned())
            .unwrap_or_else(|(resource, _)| resource);
        let plain = message_ids(&resource)
            .filter_map(|key| Some((key.to_owned(), format_plain(&bundle, key)?)))
            .collect();
        English { bundle, plain }
    })
}

impl Catalog {
    pub fn new(locale: Locale) -> Self {
        let english = english();
        if locale == Locale::En {
            return Self {
                locale,
                bundle: None,
                plain: english.plain.clone(),
            };
        }
        Self::with_bundle(locale, bundle(locale))
    }

    fn with_bundle(locale: Locale, bundle: Bundle) -> Self {
        let english = english();
        // English lists every key (the parity tests make sure), so per-key fallback is
        // settled here once instead of on every lookup.
        let plain = english
            .plain
            .iter()
            .map(|(key, fallback)| {
                let text = format_plain(&bundle, key).unwrap_or_else(|| fallback.clone());
                (key.clone(), text)
            })
            .collect();
        Self {
            locale,
            bundle: Some(bundle),
            plain,
        }
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// A message without arguments: this locale, else English, else the key itself.
    pub fn t(&self, key: &str) -> String {
        match self.plain.get(key) {
            Some(text) => text.clone(),
            // A message with arguments asked for without them still reads sensibly.
            None => self.tf(key, &[]),
        }
    }

    /// A message with arguments: this locale, else English, else the key itself.
    pub fn tf(&self, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
        let fluent = fluent_args(args);
        let args = (!args.is_empty()).then_some(&fluent);
        if let Some(text) = self.bundle.as_ref().and_then(|b| format_args(b, key, args)) {
            return text;
        }
        format_english(key, args)
    }
}

fn fluent_args<'a>(args: &[(&'a str, FluentValue<'a>)]) -> FluentArgs<'a> {
    let mut fluent = FluentArgs::with_capacity(args.len());
    for (name, value) in args {
        fluent.set(*name, value.clone());
    }
    fluent
}

/// A message in English, else the key itself (D-151).
fn format_english(key: &str, args: Option<&FluentArgs<'_>>) -> String {
    let english = &english().bundle;
    match english.get_message(key).and_then(|m| m.value()) {
        Some(pattern) => {
            // Best effort: Fluent shows a missing argument as `{$name}`.
            let mut errors = Vec::new();
            english
                .format_pattern(pattern, args, &mut errors)
                .into_owned()
        }
        None => key.to_owned(),
    }
}

static EPOCH: AtomicU64 = AtomicU64::new(0);

/// The active catalog. Starts in English; `main` switches to the user's language
/// before the first frame (D-150), and tests stay in English whatever the host's
/// Windows language, so they don't depend on the machine they run on.
static ACTIVE: LazyLock<RwLock<Arc<Catalog>>> =
    LazyLock::new(|| RwLock::new(Arc::new(Catalog::new(Locale::En))));

thread_local! {
    static CACHED: RefCell<Option<(u64, Arc<Catalog>)>> = const { RefCell::new(None) };
}

/// Runs `f` with this thread's copy of the active catalog, refreshing it only when
/// the locale changed since (D-151).
fn with_catalog<R>(f: impl FnOnce(&Catalog) -> R) -> R {
    #[cfg(test)]
    if let Some(catalog) = TEST_CATALOG.with_borrow(Clone::clone) {
        return f(&catalog);
    }
    let epoch = EPOCH.load(Ordering::Acquire);
    CACHED.with(|cached| {
        let mut cached = cached.borrow_mut();
        if cached.as_ref().is_none_or(|(seen, _)| *seen != epoch) {
            let catalog = ACTIVE.read().unwrap_or_else(|e| e.into_inner()).clone();
            ACTIVE_READY.store(true, Ordering::Release);
            *cached = Some((epoch, catalog));
        }
        let (_, catalog) = cached.as_ref().expect("filled above");
        f(catalog)
    })
}

#[cfg(test)]
thread_local! {
    static TEST_CATALOG: RefCell<Option<Arc<Catalog>>> = const { RefCell::new(None) };
}

/// Runs `f` with [`t`] and [`tf`] on this thread reading `source` as `locale`, falling
/// back to English per key, so a test can check translated behaviour without touching
/// the locale other tests share.
#[cfg(test)]
pub fn with_test_catalog<R>(locale: Locale, source: &str, f: impl FnOnce() -> R) -> R {
    // Puts back whatever an outer call set, so nested calls are safe.
    struct Restore(Option<Arc<Catalog>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_CATALOG.set(self.0.take());
        }
    }
    let catalog = Catalog::with_bundle(locale, bundle_from(locale, source));
    let _restore = Restore(TEST_CATALOG.replace(Some(Arc::new(catalog))));
    f()
}

/// [`with_test_catalog`] with `locale`'s own bundled translation, for layout tests
/// that render real UI in every language (localization.md §15.6).
#[cfg(test)]
pub fn with_test_locale<R>(locale: Locale, f: impl FnOnce() -> R) -> R {
    with_test_catalog(locale, locale.source(), f)
}

/// A message without arguments in the active language (D-151).
pub fn t(key: &str) -> String {
    with_catalog(|catalog| catalog.t(key))
}

/// A message with arguments in the active language, such as
/// `tf("palette-language", &[("language", name.into())])` (D-151).
pub fn tf(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    with_catalog(|catalog| catalog.tf(key, args))
}

/// A message in English, for the palette's second search label (D-153).
pub fn t_en(key: &str) -> String {
    let english = english();
    match english.plain.get(key) {
        Some(text) => text.clone(),
        // Like `Catalog::t`: a message with arguments asked for without them.
        None => format_english(key, None),
    }
}

/// A message with arguments in English, for the palette's second search label (D-153).
pub fn tf_en(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    let fluent = fluent_args(args);
    format_english(key, (!args.is_empty()).then_some(&fluent))
}

/// Set once [`ACTIVE`] has been built, so the panic hook never forces it (D-75).
static ACTIVE_READY: AtomicBool = AtomicBool::new(false);

/// [`tf`] for the panic hook (D-75): it never panics, blocks or forces a lazy value,
/// so a panic inside a lookup can't become a second one here. `None` when no catalog
/// can be had that way; the caller then says it in English.
pub fn tf_in_panic(key: &str, args: &[(&str, FluentValue<'_>)]) -> Option<String> {
    // The shared catalog first, so a panic after a language switch speaks the new
    // language; this thread's copy only when the lock is busy (it may be a switch behind).
    let active = if ACTIVE_READY.load(Ordering::Acquire) {
        match ACTIVE.try_read() {
            Ok(active) => Some(Arc::clone(&active)),
            Err(std::sync::TryLockError::Poisoned(active)) => {
                Some(Arc::clone(&active.into_inner()))
            }
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    } else {
        None
    };
    let catalog = active.or_else(|| {
        CACHED
            .try_with(|cached| {
                let cached = cached.try_borrow().ok()?;
                cached.as_ref().map(|(_, catalog)| Arc::clone(catalog))
            })
            .ok()
            .flatten()
    })?;
    // English, the fallback, was built before any catalog could be.
    english_ready()?;
    Some(catalog.tf(key, args))
}

fn english_ready() -> Option<()> {
    ENGLISH.get().map(drop)
}

pub fn current_locale() -> Locale {
    with_catalog(Catalog::locale)
}

/// Switches every later lookup on every thread to `locale` (D-150).
pub fn set_locale(locale: Locale) {
    let mut active = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    ACTIVE_READY.store(true, Ordering::Release);
    if active.locale == locale {
        return;
    }
    *active = Arc::new(Catalog::new(locale));
    EPOCH.fetch_add(1, Ordering::AcqRel);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn resource(locale: Locale) -> FluentResource {
        FluentResource::try_new(locale.source().to_owned()).unwrap_or_else(|(_, errors)| {
            panic!("{}.ftl has syntax errors: {errors:?}", locale.tag())
        })
    }

    /// Message ids, plus `id.attribute` for each attribute.
    fn keys(resource: &FluentResource) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry {
                keys.insert(message.id.name.to_owned());
                for attribute in &message.attributes {
                    keys.insert(format!("{}.{}", message.id.name, attribute.id.name));
                }
            }
        }
        keys
    }

    /// A message's variables: all of them, and those it shows (not only selects on).
    #[derive(Default)]
    struct Vars<'s> {
        all: BTreeSet<&'s str>,
        shown: BTreeSet<&'s str>,
    }

    fn pattern_variables<'s>(pattern: &ast::Pattern<&'s str>, out: &mut Vars<'s>) {
        for element in &pattern.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                expression_variables(expression, out);
            }
        }
    }

    fn expression_variables<'s>(expression: &ast::Expression<&'s str>, out: &mut Vars<'s>) {
        match expression {
            ast::Expression::Inline(inline) => inline_variables(inline, true, out),
            ast::Expression::Select { selector, variants } => {
                inline_variables(selector, false, out);
                for variant in variants {
                    pattern_variables(&variant.value, out);
                }
            }
        }
    }

    fn inline_variables<'s>(
        inline: &ast::InlineExpression<&'s str>,
        shown: bool,
        out: &mut Vars<'s>,
    ) {
        match inline {
            ast::InlineExpression::VariableReference { id } => {
                out.all.insert(id.name);
                if shown {
                    out.shown.insert(id.name);
                }
            }
            ast::InlineExpression::FunctionReference { arguments, .. }
            | ast::InlineExpression::TermReference {
                arguments: Some(arguments),
                ..
            } => {
                for argument in &arguments.positional {
                    inline_variables(argument, shown, out);
                }
                for argument in &arguments.named {
                    inline_variables(&argument.value, shown, out);
                }
            }
            ast::InlineExpression::Placeable { expression } => {
                expression_variables(expression, out)
            }
            _ => {}
        }
    }

    /// Each message's variables, by key: all of them, and those it shows.
    #[allow(clippy::type_complexity)]
    fn variables_split(
        resource: &FluentResource,
    ) -> HashMap<String, (BTreeSet<String>, BTreeSet<String>)> {
        let owned = |set: BTreeSet<&str>| set.into_iter().map(str::to_owned).collect();
        let mut found = HashMap::new();
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry {
                let mut vars = Vars::default();
                if let Some(value) = &message.value {
                    pattern_variables(value, &mut vars);
                }
                for attribute in &message.attributes {
                    pattern_variables(&attribute.value, &mut vars);
                }
                found.insert(
                    message.id.name.to_owned(),
                    (owned(vars.all), owned(vars.shown)),
                );
            }
        }
        found
    }

    /// Each message's variables, by key.
    fn variables(resource: &FluentResource) -> HashMap<String, BTreeSet<String>> {
        variables_split(resource)
            .into_iter()
            .map(|(key, (all, _))| (key, all))
            .collect()
    }

    #[test]
    fn every_ftl_parses_without_errors_or_duplicates() {
        for locale in Locale::ALL {
            let resource = resource(locale);
            let mut bundle = FluentBundle::new_concurrent(vec![locale.langid()]);
            bundle.set_use_isolating(false);
            bundle
                .add_resource(resource)
                .unwrap_or_else(|errors| panic!("{}.ftl: {errors:?}", locale.tag()));
            assert!(
                !locale.source().contains('\r'),
                "{}.ftl must be LF",
                locale.tag()
            );
        }
    }

    /// The argument names each formatting call passes, by literal key, from every call
    /// site. Some are only there for a locale's plural selector (`matching_count` for
    /// `mapsets-count-filtered`), so English need not name them.
    /// Returns the slice body inside `&[ ... ]`, starting just after `&[`, stopping at its
    /// matching `]` while ignoring brackets inside string literals.
    fn slice_body(text: &str) -> &str {
        let mut depth = 1usize;
        let mut in_string = false;
        let mut escaped = false;
        for (idx, ch) in text.char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        return &text[..idx];
                    }
                }
                _ => {}
            }
        }
        ""
    }

    /// Extracts argument names from top-level `("name", expr)` tuples inside an `&[...]` slice.
    fn tuple_arg_names(args: &str, names: &mut BTreeSet<String>) {
        let mut paren = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        let bytes = args.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
                i += 1;
                continue;
            }
            match b {
                b'"' => in_string = true,
                b'(' => {
                    paren += 1;
                    if paren == 1
                        && let Some(rest) = args[i + 1..].trim_start().strip_prefix('"')
                        && let Some((name, after)) = rest.split_once('"')
                        && after.trim_start().starts_with(',')
                    {
                        names.insert(name.to_owned());
                    }
                }
                b')' => paren = paren.saturating_sub(1),
                _ => {}
            }
            i += 1;
        }
    }

    fn call_args() -> HashMap<String, BTreeSet<String>> {
        const CALLS: [&str; 3] = ["i18n::tf(", "i18n::tf_en(", "i18n::tf_in_panic("];
        let mut found: HashMap<String, BTreeSet<String>> = HashMap::new();
        for (_, source) in sources() {
            for call in CALLS {
                for (at, _) in source
                    .match_indices(call)
                    .filter(|(at, _)| !source[..*at].ends_with('"'))
                {
                    let Some(rest) = source[at + call.len()..].trim_start().strip_prefix('"')
                    else {
                        continue;
                    };
                    let Some((key, rest)) = rest.split_once('"') else {
                        continue;
                    };
                    let Some(args) = rest
                        .trim_start()
                        .strip_prefix(',')
                        .and_then(|r| r.trim_start().strip_prefix("&["))
                    else {
                        continue;
                    };
                    let body = slice_body(args);
                    let names = found.entry(key.to_owned()).or_default();
                    tuple_arg_names(body, names);
                }
            }
        }
        found
    }

    #[test]
    fn call_args_see_extra_plural_counts() {
        let args = call_args();
        let expected_filtered: BTreeSet<String> = ["count", "matching", "matching_count", "shown"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(args["mapsets-count-filtered"], expected_filtered);
        assert!(
            !args["mapsets-count"].contains("matching_count"),
            "slice scan must not bleed past multi-line `],` into later calls"
        );
        let expected_unreadable: BTreeSet<String> =
            ["count", "files"].into_iter().map(str::to_owned).collect();
        assert_eq!(args["hsimport-unreadable"], expected_unreadable);
    }

    /// Every locale has the English keys. Each message shows every variable English
    /// shows, and uses no variable beyond English's and what its call sites pass, so a
    /// locale may select on an extra plural count, or leave out one English only
    /// selects on (`ja` has no plural forms).
    #[test]
    fn every_locale_has_exactly_the_english_keys_and_variables() {
        let english = resource(Locale::En);
        let (english_keys, english_vars) = (keys(&english), variables_split(&english));
        assert!(!english_keys.is_empty());
        let passed = call_args();
        let none = BTreeSet::new();
        for locale in Locale::ALL.into_iter().skip(1) {
            let resource = resource(locale);
            let found = keys(&resource);
            let missing: Vec<_> = english_keys.difference(&found).collect();
            let extra: Vec<_> = found.difference(&english_keys).collect();
            assert!(missing.is_empty(), "{}.ftl lacks {missing:?}", locale.tag());
            assert!(extra.is_empty(), "{}.ftl has stale {extra:?}", locale.tag());
            let vars = variables_split(&resource);
            for (key, (all, shown)) in &english_vars {
                let tag = locale.tag();
                let (their_all, their_shown) = &vars[key];
                let unshown: Vec<_> = shown.difference(their_shown).collect();
                assert!(
                    unshown.is_empty(),
                    "{tag}.ftl `{key}` never shows {unshown:?}"
                );
                let passed = passed.get(key).unwrap_or(&none);
                let unknown: Vec<_> = their_all
                    .iter()
                    .filter(|v| !all.contains(*v) && !passed.contains(*v))
                    .collect();
                assert!(
                    unknown.is_empty(),
                    "{tag}.ftl `{key}` uses unknown {unknown:?}"
                );
            }
        }
    }

    #[test]
    fn every_message_formats_cleanly_with_its_arguments() {
        let english_vars = variables(&resource(Locale::En));
        let passed = call_args();
        for locale in Locale::ALL {
            let bundle = bundle(locale);
            for (key, names) in &english_vars {
                let pattern = bundle
                    .get_message(key)
                    .and_then(|m| m.value())
                    .unwrap_or_else(|| panic!("{}: `{key}` has no value", locale.tag()));
                // Exercise zero, one, few and many branches (e.g. Russian CLDR plurals).
                for sample in [0_usize, 1, 2, 5] {
                    let mut args = FluentArgs::new();
                    for name in names.iter().chain(passed.get(key).into_iter().flatten()) {
                        args.set(name.as_str(), FluentValue::from(sample));
                    }
                    let mut errors = Vec::new();
                    let text = bundle.format_pattern(pattern, Some(&args), &mut errors);
                    assert!(
                        errors.is_empty(),
                        "{} `{key}` (n={sample}): {errors:?}",
                        locale.tag()
                    );
                    assert!(
                        !text.contains('\u{2068}') && !text.contains('\u{2069}'),
                        "D-151 isolation marks"
                    );
                    assert!(
                        !text.trim().is_empty(),
                        "{} `{key}` (n={sample}) is empty",
                        locale.tag()
                    );
                }
            }
        }
    }

    /// Every `.rs` file under `src/`, editor included (localization.md §15.7, Phases 2
    /// and 3).
    fn sources() -> Vec<(std::path::PathBuf, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    out.push((path, text));
                }
            }
        }
        let mut out = Vec::new();
        walk(
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut out,
        );
        assert!(out.len() > 20, "found only {} sources", out.len());
        out
    }

    /// The literal first argument of every `i18n::t`, `tf`, `t_en`, `tf_en` and
    /// `tf_in_panic` call in `source`, whatever its prefix and whatever else shares its
    /// line, so a misspelt key is caught even where the line scan below skips.
    fn called_keys(source: &str) -> BTreeSet<String> {
        const CALLS: [&str; 5] = [
            "i18n::t(",
            "i18n::tf(",
            "i18n::t_en(",
            "i18n::tf_en(",
            "i18n::tf_in_panic(",
        ];
        let mut found = BTreeSet::new();
        for call in CALLS {
            // A call names its key; these tables name the calls, in quotes.
            for (at, _) in source
                .match_indices(call)
                .filter(|(at, _)| !source[..*at].ends_with('"'))
            {
                let rest = source[at + call.len()..].trim_start();
                if let Some(literal) = rest.strip_prefix('"') {
                    let key = literal.split('"').next().unwrap_or_default();
                    found.insert(key.to_owned());
                }
            }
        }
        found
    }

    /// Every string literal in `source` shaped like a message id whose first word starts
    /// some English key, leaving out egui ids and storage keys, which share the look
    /// (`"export-advanced"` names a header's open state, and a panel's id is one too).
    /// This finds keys kept in tables and constants; `called_keys` covers direct calls.
    fn named_keys(source: &str, prefixes: &BTreeSet<&str>) -> BTreeSet<String> {
        const IDS: [&str; 15] = [
            "Id::new(",
            "id_salt(",
            "::top(",
            "::left(",
            "::right(",
            "::bottom(",
            "Area::new(",
            ".with(",
            "push_id(",
            "set_string(",
            "get_string(",
            "flag(",
            "committed(",
            "text_field(",
            "make_persistent_id(",
        ];
        let mut found = BTreeSet::new();
        for line in source.lines() {
            if IDS.iter().any(|id| line.contains(id)) {
                continue;
            }
            for literal in line.split('"').skip(1).step_by(2) {
                let shaped = literal.contains('-')
                    && !literal.ends_with('-')
                    && literal
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
                let prefix = literal.split('-').next().unwrap_or_default();
                if shaped && prefixes.contains(prefix) && literal != "no-such-message" {
                    found.insert(literal.to_owned());
                }
            }
        }
        found
    }

    #[test]
    fn every_key_the_code_names_is_in_english_and_every_english_key_is_used() {
        let english = keys(&resource(Locale::En));
        let prefixes: BTreeSet<&str> = english
            .iter()
            .filter_map(|key| key.split('-').next())
            .collect();
        let named: BTreeSet<String> = sources()
            .iter()
            .flat_map(|(_, s)| named_keys(s, &prefixes).into_iter().chain(called_keys(s)))
            .filter(|key| key != "no-such-message")
            .collect();
        let missing: Vec<_> = named.difference(&english).collect();
        assert!(missing.is_empty(), "en.ftl lacks {missing:?}");
        // `keys-action-*` ids are built from `Shortcut::id`; shortcuts.rs tests those.
        let unused: Vec<_> = english
            .iter()
            .filter(|key| !key.starts_with("keys-action-") && !named.contains(*key))
            .collect();
        assert!(unused.is_empty(), "en.ftl has unused {unused:?}");
    }

    /// D-75: the panic hook's lookup reads the active language, and English is ready.
    #[test]
    fn the_panic_hook_lookup_reads_the_catalog() {
        let _ = t("language-label");
        let text = tf_in_panic("crash-details", &[("path", "C:\\crash.log".into())]);
        assert_eq!(
            text.as_deref(),
            Some("The details are in C:\\crash.log. Include that file when you report this.")
        );
        // A catalog this thread is already using is read without borrowing it again.
        let nested = with_catalog(|_| tf_in_panic("crash-title", &[]));
        assert_eq!(nested.as_deref(), Some("hitsounds-rs crashed"));
    }

    #[test]
    fn lookups_fall_back_to_english_then_to_the_key() {
        let catalog = Catalog::new(Locale::Ja);
        assert_eq!(catalog.t("language-label"), "言語");
        assert_eq!(catalog.t("no-such-message"), "no-such-message");
        let text = catalog.tf("palette-language", &[("language", "Español".into())]);
        assert!(text.ends_with("Español"), "{text}");
        // A message with arguments asked for without them still reads in English.
        // A locale missing messages reads them in English, plain or with arguments.
        let partial = Catalog::with_bundle(
            Locale::Ja,
            bundle_from(Locale::Ja, "language-label = 言語\n"),
        );
        assert_eq!(partial.t("language-label"), "言語");
        assert_eq!(partial.t("no-such-message"), "no-such-message");
        assert_eq!(
            partial.tf("language-system-default", &[("language", "日本語".into())]),
            "System default (日本語)"
        );
        // Asked for without its argument, it still reads in English.
        assert!(
            partial
                .t("language-system-default")
                .starts_with("System default (")
        );
        assert!(t_en("language-system-default").starts_with("System default ("));
        let english = Catalog::new(Locale::En);
        assert_eq!(english.t("language-label"), "Language");
        assert_eq!(t_en("language-label"), "Language");
        assert_eq!(t_en("no-such-message"), "no-such-message");
        assert_eq!(
            english.tf("language-system-default", &[("language", "English".into())]),
            "System default (English)"
        );
    }

    #[test]
    fn tests_start_in_english_whatever_windows_says() {
        assert_eq!(current_locale(), Locale::En);
        assert_eq!(t("language-label"), "Language");
    }

    #[test]
    fn tags_round_trip_and_windows_names_map_to_shipped_locales() {
        for locale in Locale::ALL {
            assert_eq!(Locale::from_tag(locale.tag()), Some(locale));
        }
        assert_eq!(Locale::from_tag("ZH_cn"), Some(Locale::ZhCn));
        assert_eq!(Locale::from_tag("fr"), None);
        assert_eq!(resolve_locale(Some("ko")), Locale::Ko);
        for (windows, expected) in [
            ("ja-JP", Locale::Ja),
            ("ja", Locale::Ja),
            ("zh-CN", Locale::ZhCn),
            ("zh-Hans-CN", Locale::ZhCn),
            ("zh-Hans", Locale::ZhCn),
            ("zh-SG", Locale::ZhCn),
            ("zh-Hans-HK", Locale::ZhCn),
            ("zh-Hant-TW", Locale::En),
            ("zh-TW", Locale::En),
            ("zh-HK", Locale::En),
            ("ko-KR", Locale::Ko),
            ("ru-RU", Locale::Ru),
            ("ru-UA", Locale::Ru),
            ("es-MX", Locale::Es),
            ("es-ES", Locale::Es),
            ("es-419", Locale::Es),
            ("en-US", Locale::En),
            ("en-GB", Locale::En),
            ("fr-FR", Locale::En),
            ("de-DE", Locale::En),
            ("", Locale::En),
        ] {
            assert_eq!(Locale::from_windows_tag(windows), expected, "{windows}");
        }
        // A list of preferred languages (Linux's LANGUAGE) skips what has no translation,
        // English being one that does.
        for (tag, expected) in [
            ("ja", Some(Locale::Ja)),
            ("en", Some(Locale::En)),
            ("en-US", Some(Locale::En)),
            ("zh-CN", Some(Locale::ZhCn)),
            ("zh-TW", None),
            ("zh-Hant", None),
            ("fr-FR", None),
            ("", None),
        ] {
            assert_eq!(Locale::from_language_tag(tag), expected, "{tag}");
        }
    }

    // D-152: the bundled fonts, read as egui reads them.
    const INTER: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");
    const INTER_DISPLAY: &[u8] = include_bytes!("../assets/InterDisplay-Medium.ttf");
    const PLEX_MONO: &[u8] = include_bytes!("../assets/IBMPlexMono-Medium.ttf");
    const NOTO_CJK: &[u8] = include_bytes!("../assets/NotoSansCJK-Regular.ttc");

    fn covers(face: &ttf_parser::Face<'_>, c: char) -> bool {
        face.glyph_index(c).is_some_and(|g| g.0 != 0)
    }

    #[test]
    fn cjk_faces_are_the_named_regions_and_load_in_ab_glyph() {
        use ab_glyph::Font;
        assert_eq!(ttf_parser::fonts_in_collection(NOTO_CJK), Some(10));
        for (index, postscript) in [
            (CJK_FACE_JP, "NotoSansCJKjp-Regular"),
            (CJK_FACE_KR, "NotoSansCJKkr-Regular"),
            (CJK_FACE_SC, "NotoSansCJKsc-Regular"),
        ] {
            let face = ttf_parser::Face::parse(NOTO_CJK, index).unwrap();
            let name = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME && n.is_unicode())
                .find_map(|n| n.to_string());
            assert_eq!(name.as_deref(), Some(postscript), "face {index}");
            // epaint loads fonts this way; a CFF2 face would fail here.
            let font = ab_glyph::FontRef::try_from_slice_and_index(NOTO_CJK, index).unwrap();
            let glyph = font.glyph_id('語').with_scale(24.0);
            assert!(font.outline_glyph(glyph).is_some(), "face {index} draws 語");
        }
        for font in [INTER, INTER_DISPLAY, PLEX_MONO] {
            ab_glyph::FontRef::try_from_slice(font).unwrap();
        }
    }

    /// D-152: ideographs and Hangul sit on the Latin line in a mixed label, such as a
    /// Japanese song title beside a difficulty name. egui centres each font's line box
    /// rather than sharing a baseline, which theme's `CJK_BASELINE_SHIFT` corrects; this
    /// checks the visual centres of the glyphs as egui lays them out.
    #[test]
    fn cjk_glyphs_centre_on_the_latin_line() {
        use eframe::egui::{Color32, Context, FontFamily, FontId, RawInput};
        for locale in [Locale::Ja, Locale::ZhCn, Locale::Ko] {
            with_test_catalog(locale, "", || {
                let ctx = Context::default();
                crate::theme::install(&ctx);
                let _ = ctx.run(RawInput::default(), |_| {});
                for (family, size) in [
                    (FontFamily::Proportional, crate::theme::BODY_SIZE),
                    (FontFamily::Proportional, crate::theme::TITLE_SIZE),
                    (crate::theme::display_family(), crate::theme::HEADING_SIZE),
                ] {
                    let galley = ctx.fonts_mut(|f| {
                        f.layout_no_wrap(
                            "H語한H".to_owned(),
                            FontId::new(size, family.clone()),
                            Color32::WHITE,
                        )
                    });
                    let row = &galley.rows[0];
                    let centre = |i: usize| {
                        let g = &row.glyphs[i];
                        g.pos.y + g.uv_rect.offset.y + g.uv_rect.size.y / 2.0
                    };
                    let latin = centre(0);
                    for i in [1, 2] {
                        let off = centre(i) - latin;
                        // Untweaked, 語 sat 1.5 px low at 13 px; within 0.05 em is
                        // the pixel rounding of the glyph positions.
                        assert!(
                            off.abs() <= 0.05 * size,
                            "{} at {size} px: glyph {i} sits {off:.2} px off the Latin centre",
                            locale.tag()
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn latin_fonts_cover_russian_and_spanish() {
        let letters = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя\
                       ÁÉÍÓÚÜÑáéíóúüñ¿¡«»—–…№";
        for (name, font) in [
            ("Inter", INTER),
            ("Inter Display", INTER_DISPLAY),
            ("IBM Plex Mono", PLEX_MONO),
        ] {
            let face = ttf_parser::Face::parse(font, 0).unwrap();
            let missing: String = letters.chars().filter(|&c| !covers(&face, c)).collect();
            assert!(missing.is_empty(), "{name} lacks {missing:?}");
        }
    }

    #[test]
    fn every_ftl_character_has_a_glyph() {
        let inter = ttf_parser::Face::parse(INTER, 0).unwrap();
        // The picker lists every native name in whichever language is active.
        let names: String = Locale::ALL.iter().map(|l| l.native_name()).collect();
        for locale in Locale::ALL {
            let cjk = ttf_parser::Face::parse(NOTO_CJK, locale.cjk_face()).unwrap();
            let missing: BTreeSet<char> = locale
                .source()
                .chars()
                .chain(names.chars())
                .filter(|c| !c.is_whitespace())
                .filter(|&c| !covers(&inter, c) && !covers(&cjk, c))
                .collect();
            assert!(
                missing.is_empty(),
                "{}.ftl would draw tofu for {missing:?}",
                locale.tag()
            );
        }
    }

    #[test]
    fn macos_shortcut_symbols_have_glyphs_in_proportional_and_monospace() {
        let inter = ttf_parser::Face::parse(INTER, 0).unwrap();
        let inter_display = ttf_parser::Face::parse(INTER_DISPLAY, 0).unwrap();
        let plex = ttf_parser::Face::parse(PLEX_MONO, 0).unwrap();
        let symbols = "⌘⌥⇧⌃+=-";
        for locale in Locale::ALL {
            let cjk = ttf_parser::Face::parse(NOTO_CJK, locale.cjk_face()).unwrap();
            for ch in symbols.chars() {
                assert!(
                    covers(&inter, ch) || covers(&cjk, ch),
                    "Proportional lacks {ch:?} for {}",
                    locale.tag()
                );
                assert!(
                    covers(&plex, ch) || covers(&inter, ch) || covers(&cjk, ch),
                    "Monospace lacks {ch:?} for {}",
                    locale.tag()
                );
                assert!(
                    covers(&inter_display, ch) || covers(&inter, ch) || covers(&cjk, ch),
                    "Display lacks {ch:?} for {}",
                    locale.tag()
                );
            }
        }
    }

    #[test]
    fn platform_aware_copy_formats_for_windows_linux_and_macos() {
        for locale in Locale::ALL {
            with_test_locale(locale, || {
                let tag = locale.tag();
                for (macos, os) in [(false, "windows"), (false, "linux"), (true, "macos")] {
                    let zoom_in = crate::shortcuts::t_for("menu-zoom-in-gesture", macos, os);
                    let zoom_out = crate::shortcuts::t_for("menu-zoom-out-gesture", macos, os);
                    let add_point =
                        crate::shortcuts::t_for("settings-adding-a-volume-point-takes", macos, os);
                    let ui_scale = crate::shortcuts::t_for(
                        "settings-makes-text-and-controls-larger",
                        macos,
                        os,
                    );
                    let bind_help =
                        crate::shortcuts::t_for("settings-click-change-and-press-the", macos, os);
                    // Pasting files into the library (D-124) names the OS's shortcut, and
                    // *Show in* its file manager.
                    let paste = crate::shortcuts::t_for("key-paste", macos, os);
                    let browser = crate::shortcuts::t_for("browser-reveal", macos, os);
                    let shift_drag = crate::shortcuts::t_for("key-shift-drag", macos, os);
                    let midi_help = crate::shortcuts::t_for("midi-offset-help", macos, os);
                    let follow = t("settings-follow-the-windows-setting");
                    let following = t("settings-following-the-windows-animation-setting");

                    for neutral in [&ui_scale, &follow, &following] {
                        assert!(
                            !neutral.contains("Windows"),
                            "{tag} ({os}) still mentions Windows: {neutral}"
                        );
                    }
                    if macos {
                        assert!(zoom_in.contains('⌥') && zoom_out.contains('⌥'), "{tag}");
                        assert!(add_point.contains('⌘') && add_point.contains("⌘Z"), "{tag}");
                        assert!(ui_scale.contains("⌘=") && ui_scale.contains("⌘-"), "{tag}");
                        assert!(
                            bind_help.contains('⌘')
                                && bind_help.contains('⇧')
                                && bind_help.contains('⌥'),
                            "{tag}"
                        );
                        assert!(shift_drag.contains('⇧'), "{tag}");
                        // The Shift of the offset field's arrow keys is named as the Mac
                        // does.
                        assert!(
                            midi_help.contains('⇧') && !midi_help.contains("Shift"),
                            "{tag}: {midi_help}"
                        );
                        assert!(paste.contains("⌘V"), "{tag}");
                        assert!(
                            browser.contains("Finder") || browser.contains("访达"),
                            "{tag}: {browser}"
                        );
                    } else {
                        assert!(!zoom_in.contains('⌥') && zoom_in.contains("Alt"), "{tag}");
                        assert!(add_point.contains("Ctrl+"), "{tag}");
                        assert!(
                            ui_scale.contains("Ctrl+=") && ui_scale.contains("Ctrl+-"),
                            "{tag}"
                        );
                        assert!(shift_drag.contains("Shift+"), "{tag}");
                        assert!(
                            midi_help.contains("Shift") && !midi_help.contains('⇧'),
                            "{tag}: {midi_help}"
                        );
                        assert!(paste.contains("Ctrl+V"), "{tag}");
                        if os == "linux" {
                            assert!(!browser.contains("Windows"), "{tag}: {browser}");
                            assert!(!browser.contains("Finder"), "{tag}: {browser}");
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn drum_separation_copy_formats_for_windows_linux_and_macos() {
        for locale in Locale::ALL {
            with_test_locale(locale, || {
                let tag = locale.tag();
                for (macos, os, expected_lib, expected_script) in [
                    (false, "windows", "onnxruntime.dll", "make-drums-model.ps1"),
                    (false, "linux", "libonnxruntime.so", "make-drums-model.sh"),
                    (true, "macos", "libonnxruntime.dylib", "make-drums-model.sh"),
                ] {
                    for key in [
                        "project-onnx-runtime-onnxruntime-dll-is",
                        "settings-onnx-runtime-onnxruntime-dll-is",
                        "rail-no-runtime",
                    ] {
                        let text = crate::shortcuts::t_for(key, macos, os);
                        assert!(
                            text.contains(expected_lib),
                            "{tag} ({os}) `{key}` missing {expected_lib}: {text}"
                        );
                    }
                    for key in [
                        "settings-make-drums-model-ps1-made",
                        "settings-2-right-click-make-drums",
                        "worker-model-script",
                    ] {
                        let text = crate::shortcuts::t_for(key, macos, os);
                        assert!(
                            text.contains(expected_script),
                            "{tag} ({os}) `{key}` missing {expected_script}: {text}"
                        );
                    }
                    let step1 =
                        crate::shortcuts::t_for("settings-1-write-the-script-explorer", macos, os);
                    if os == "macos" {
                        assert!(
                            step1.contains("Finder") || step1.contains("访达"),
                            "{tag} (macos): {step1}"
                        );
                    } else if os == "linux" {
                        assert!(
                            !step1.contains("Explorer")
                                && !step1.contains("Finder")
                                && !step1.contains("访达"),
                            "{tag} (linux): {step1}"
                        );
                    }
                }
            });
        }
    }
}
