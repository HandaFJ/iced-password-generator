use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, checkbox, column, container, progress_bar, row, scrollable, slider, stack, text,
    text_input, Space,
};
use iced::{clipboard, Color, Element, Font, Length, Task, Theme};
use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use std::collections::HashSet;
use std::time::Duration;

const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";
const DEFAULT_SYMBOLS: &str = "!@#$%&*-_+=?";
const AMBIGUOUS_CHARS: &str = "0Oo1lI|'\"`";
const KEYBOARD_ROWS: &[&str] = &[
    "1234567890",
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm",
];
const MAX_HISTORY: usize = 15;
const JAPANESE_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/NotoSansJP-Regular.ttf");
const JAPANESE_FONT: Font = Font::with_name("Noto Sans JP");

pub fn main() -> iced::Result {
    iced::application(
        PasswordGenApp::new,
        PasswordGenApp::update,
        PasswordGenApp::view, 
    )
    .title("パスワード生成ツール")
    .font(JAPANESE_FONT_BYTES)
    .default_font(JAPANESE_FONT)
    .theme(PasswordGenApp::theme)
    .window_size((760.0, 860.0))
    .run()
}

#[derive(Debug, Clone)]
enum Message {
    LengthSliderChanged(u8),
    LengthInputChanged(String),
    ToggleUpper(bool),
    ToggleLower(bool),
    ToggleDigits(bool),
    ToggleSymbols(bool),
    SymbolsChanged(String),
    ToggleExcludeAmbiguous(bool),
    ToggleNoConsecutiveRepeat(bool),
    ToggleNoSequential(bool),
    CustomExcludeChanged(String),
    ToggleMaskPassword(bool),
    ToggleMaskHistory(bool),
    Generate,
    CopyCurrent,
    CopyHistoryItem(usize),
    DeleteHistoryItem(usize),
    ClearHistory,
    ResetSettings,
    HideToast(u64),
    ToggleTheme,
}

struct PasswordGenApp {
    // 設定項目
    length: u8,
    length_input: String,
    use_upper: bool,
    use_lower: bool,
    use_digits: bool,
    use_symbols: bool,
    custom_symbols: String,
    exclude_ambiguous: bool,
    no_consecutive_repeat: bool,
    no_sequential: bool,
    custom_exclude: String,

    // 表示・状態
    mask_password: bool,
    mask_history: bool,
    generated_password: String,
    entropy_bits: f64,
    error_message: Option<String>,
    history: Vec<String>,

    // トースト管理
    toast_message: Option<String>,
    toast_id: u64,
    dark_mode: bool,
}

impl PasswordGenApp {
    fn theme(&self) -> Theme {
        if self.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn new() -> (Self, Task<Message>) {
        let mut app = Self {
            length: 16,
            length_input: "16".to_string(),
            use_upper: true,
            use_lower: true,
            use_digits: true,
            use_symbols: true,
            custom_symbols: DEFAULT_SYMBOLS.to_string(),
            exclude_ambiguous: false,
            no_consecutive_repeat: false,
            no_sequential: false,
            custom_exclude: String::new(),
            mask_password: false,
            mask_history: true,
            generated_password: String::new(),
            entropy_bits: 0.0,
            error_message: None,
            history: Vec::new(),
            toast_message: None,
            toast_id: 0,
            dark_mode: true,
        };
        app.generate_password(false);
        (app, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::LengthSliderChanged(val) => {
                self.length = val.clamp(4, 128);
                self.length_input = self.length.to_string();
                self.generate_password(false);
            }
            Message::LengthInputChanged(val) => {
                self.length_input = val.clone();
                if let Ok(parsed) = val.parse::<u8>() {
                    if (4..=128).contains(&parsed) {
                        self.length = parsed;
                        self.generate_password(false);
                    }
                }
            }
            Message::ToggleUpper(v) => {
                self.use_upper = v;
                self.generate_password(false);
            }
            Message::ToggleLower(v) => {
                self.use_lower = v;
                self.generate_password(false);
            }
            Message::ToggleDigits(v) => {
                self.use_digits = v;
                self.generate_password(false);
            }
            Message::ToggleSymbols(v) => {
                self.use_symbols = v;
                self.generate_password(false);
            }
            Message::SymbolsChanged(v) => {
                self.custom_symbols = v;
                self.generate_password(false);
            }
            Message::ToggleExcludeAmbiguous(v) => {
                self.exclude_ambiguous = v;
                self.generate_password(false);
            }
            Message::ToggleNoConsecutiveRepeat(v) => {
                self.no_consecutive_repeat = v;
                self.generate_password(false);
            }
            Message::ToggleNoSequential(v) => {
                self.no_sequential = v;
                self.generate_password(false);
            }
            Message::CustomExcludeChanged(v) => {
                self.custom_exclude = v;
                self.generate_password(false);
            }
            Message::ToggleMaskPassword(v) => {
                self.mask_password = v;
            }
            Message::ToggleMaskHistory(v) => {
                self.mask_history = v;
            }
            Message::Generate => {
                self.generate_password(true);
            }
            Message::CopyCurrent => {
                if !self.generated_password.is_empty() && self.error_message.is_none() {
                    let pw = self.generated_password.clone();
                    return self.copy_with_toast(pw, "パスワードをコピーしました");
                }
            }
            Message::CopyHistoryItem(idx) => {
                if let Some(pw) = self.history.get(idx).cloned() {
                    return self.copy_with_toast(pw, "履歴からコピーしました");
                }
            }
            Message::DeleteHistoryItem(idx) => {
                if idx < self.history.len() {
                    self.history.remove(idx);
                }
            }
            Message::ClearHistory => {
                self.history.clear();
                return self.show_toast("履歴をすべて消去しました");
            }
            Message::ResetSettings => {
                self.length = 16;
                self.length_input = "16".to_string();
                self.use_upper = true;
                self.use_lower = true;
                self.use_digits = true;
                self.use_symbols = true;
                self.custom_symbols = DEFAULT_SYMBOLS.to_string();
                self.exclude_ambiguous = false;
                self.no_consecutive_repeat = false;
                self.no_sequential = false;
                self.custom_exclude.clear();
                self.generate_password(false);
                return self.show_toast("設定を初期状態に戻しました");
            }
            Message::HideToast(id) => {
                if self.toast_id == id {
                    self.toast_message = None;
                }
            }
            Message::ToggleTheme => {
                self.dark_mode = !self.dark_mode;
            }
        }
        Task::none()
    }

    fn copy_with_toast(&mut self, text_to_copy: String, msg: &str) -> Task<Message> {
        let toast_task = self.show_toast(msg);
        Task::batch([clipboard::write(text_to_copy), toast_task])
    }

    fn show_toast(&mut self, msg: &str) -> Task<Message> {
        self.toast_id = self.toast_id.wrapping_add(1);
        let current_id = self.toast_id;
        self.toast_message = Some(msg.to_string());

        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(2800)).await;
                current_id
            },
            Message::HideToast,
        )
    }

    fn generate_password(&mut self, record_history: bool) {
        // 入力値の整合性チェック
        if let Ok(parsed) = self.length_input.parse::<u8>() {
            if !(4..=128).contains(&parsed) {
                self.error_message = Some("パスワード長は 4 〜 128 の範囲で指定してください。".to_string());
                return;
            }
        } else {
            self.error_message = Some("パスワード長には有効な数値を入力してください。".to_string());
            return;
        }

        // 除外セットの構築
        let mut excluded: HashSet<char> = self.custom_exclude.chars().collect();
        if self.exclude_ambiguous {
            excluded.extend(AMBIGUOUS_CHARS.chars());
        }

        let filter_chars = |src: &str| -> Vec<char> {
            let mut seen = HashSet::new();
            src.chars()
                .filter(|c| !excluded.contains(c) && !c.is_control() && seen.insert(*c))
                .collect()
        };

        let mut active_pools: Vec<(&str, Vec<char>)> = Vec::new();
        if self.use_upper {
            active_pools.push(("英大文字", filter_chars(UPPERCASE)));
        }
        if self.use_lower {
            active_pools.push(("英小文字", filter_chars(LOWERCASE)));
        }
        if self.use_digits {
            active_pools.push(("数字", filter_chars(DIGITS)));
        }
        if self.use_symbols {
            active_pools.push(("記号", filter_chars(&self.custom_symbols)));
        }

        if active_pools.is_empty() {
            self.error_message = Some("少なくとも1つ以上の文字種を有効にしてください。".to_string());
            self.entropy_bits = 0.0;
            return;
        }

        // 除外後に空になった文字種のチェック
        for (name, pool) in &active_pools {
            if pool.is_empty() {
                self.error_message = Some(format!(
                    "「{}」の候補文字が除外ルールにより0文字になりました。条件を緩和してください。",
                    name
                ));
                self.entropy_bits = 0.0;
                return;
            }
        }

        let len = self.length as usize;
        if len < active_pools.len() {
            self.error_message = Some(format!(
                "有効な文字種が {} 種類あるため、パスワード長は {} 文字以上を指定してください。",
                active_pools.len(),
                active_pools.len()
            ));
            self.entropy_bits = 0.0;
            return;
        }

        // 全候補プールの統合（重複排除）
        let mut combined_pool: Vec<char> = Vec::new();
        let mut seen_all = HashSet::new();
        for (_, pool) in &active_pools {
            for &ch in pool {
                if seen_all.insert(ch) {
                    combined_pool.push(ch);
                }
            }
        }

        if self.no_consecutive_repeat && combined_pool.len() < 2 && len > 1 {
            self.error_message = Some(
                "連続同一文字を禁止するには、候補文字が最低2種類以上必要です。".to_string(),
            );
            self.entropy_bits = 0.0;
            return;
        }

        // CSPRNG による生成ループ（制約条件を満たすまで最大2000回試行）
        let mut rng = OsRng;
        let max_attempts = 2000;
        let mut result_pw: Option<String> = None;

        for _ in 0..max_attempts {
            let mut chars = Vec::with_capacity(len);

            // 1. 各有効文字種から最低1文字ずつ確実に抽出（モジュロバイアスなし）
            for (_, pool) in &active_pools {
                if let Some(&ch) = pool.choose(&mut rng) {
                    chars.push(ch);
                }
            }

            // 2. 残りの文字数を全候補プールから抽出
            while chars.len() < len {
                if let Some(&ch) = combined_pool.choose(&mut rng) {
                    chars.push(ch);
                }
            }

            // 3. Fisher-Yates シャッフル
            chars.shuffle(&mut rng);

            // 4. 連続・連番ルール検証
            if self.validate_sequences(&chars) {
                result_pw = Some(chars.into_iter().collect());
                break;
            }
        }

        match result_pw {
            Some(pw) => {
                self.error_message = None;
                self.generated_password = pw.clone();
                self.entropy_bits = self.calculate_entropy(len, combined_pool.len());

                if record_history {
                    if self.history.first() != Some(&pw) {
                        self.history.insert(0, pw);
                        if self.history.len() > MAX_HISTORY {
                            self.history.truncate(MAX_HISTORY);
                        }
                    }
                }
            }
            None => {
                self.error_message = Some(
                    "制約が厳しすぎるため条件を満たすパスワードを生成できませんでした。文字種を増やすか連続制限を解除してください。"
                        .to_string(),
                );
                self.entropy_bits = 0.0;
            }
        }
    }

    fn validate_sequences(&self, chars: &[char]) -> bool {
        if self.no_consecutive_repeat {
            for w in chars.windows(2) {
                if w[0] == w[1] {
                    return false;
                }
            }
        }

        if self.no_sequential && chars.len() >= 3 {
            for w in chars.windows(3) {
                let a = w[0].to_ascii_lowercase();
                let b = w[1].to_ascii_lowercase();
                let c = w[2].to_ascii_lowercase();

                // アルファベット・数字の昇順/降順連番チェック (例: abc, cba, 123, 321)
                if a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric() && c.is_ascii_alphanumeric()
                {
                    let d1 = (b as i32) - (a as i32);
                    let d2 = (c as i32) - (b as i32);
                    if (d1 == 1 && d2 == 1) || (d1 == -1 && d2 == -1) {
                        return false;
                    }
                }

                // キーボード配列上の連番チェック (例: qwe, ewq, asd)
                let seq: String = [a, b, c].iter().collect();
                let rev_seq: String = [c, b, a].iter().collect();
                for row in KEYBOARD_ROWS {
                    if row.contains(&seq) || row.contains(&rev_seq) {
                        return false;
                    }
                }
            }
        }

        true
    }

    fn calculate_entropy(&self, len: usize, pool_size: usize) -> f64 {
        if pool_size <= 1 || len == 0 {
            return 0.0;
        }
        let mut effective_pool = pool_size as f64;
        // 連続同一文字禁止時は2文字目以降の選択肢が実質 (N - 1) になるため反映
        if self.no_consecutive_repeat && effective_pool > 2.0 {
            effective_pool -= 0.5;
        }
        (len as f64) * effective_pool.log2()
    }

    fn strength_info(&self) -> (&'static str, Color, f32, &'static str) {
        let bits = self.entropy_bits;
        if bits < 40.0 {
            (
                "弱い (Weak)",
                Color::from_rgb(0.90, 0.28, 0.28),
                (bits / 100.0).clamp(0.05, 0.25) as f32,
                "推測目安: 数秒〜数時間（総当たり攻撃に脆弱）",
            )
        } else if bits < 60.0 {
            (
                "普通 (Fair)",
                Color::from_rgb(0.92, 0.65, 0.18),
                (bits / 100.0).clamp(0.35, 0.55) as f32,
                "推測目安: 数日〜数ヶ月（一般的な用途向け）",
            )
        } else if bits < 80.0 {
            (
                "強い (Strong)",
                Color::from_rgb(0.25, 0.75, 0.45),
                (bits / 100.0).clamp(0.65, 0.80) as f32,
                "推測目安: 数百年以上（重要なアカウント推奨）",
            )
        } else {
            (
                "非常に強い (Very Strong)",
                Color::from_rgb(0.18, 0.65, 0.95),
                1.0,
                "推測目安: 実質解読不可能（暗号鍵・マスターパスワード水準）",
            )
        }
    }

    fn view(&self) -> Element<'_, Message> {
        // 1. ヘッダー
        let header = row![
            column![
                text("パスワード生成ツール").size(22),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            button(text(if self.dark_mode { "ライトに切替" } else { "ダークに切替" }).size(13))
                .on_press(Message::ToggleTheme)
                .padding([6, 12]),
            button(text("設定リセット").size(13))
                .on_press(Message::ResetSettings)
                .padding([6, 12]),
            
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        // 2. メインカード（生成結果・強度）
        let display_pw = if let Some(err) = &self.error_message {
            text(err)
                .size(15)
                .style(text::secondary)
        } else if self.mask_password {
            text("•".repeat(self.generated_password.chars().count()))
                .size(22)
                .font(iced::Font::MONOSPACE)
        } else {
            text(&self.generated_password)
                .size(22)
                .font(iced::Font::MONOSPACE)
        };

        let pw_box = container(
            scrollable(display_pw).direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            )),
        )
        .width(Length::Fill)
        .padding(14)
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.background.weak.color.into()),
                border: iced::Border {
                    color: palette.background.strong.color,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }
        });

        let (label, bar_color, ratio, crack_hint) = self.strength_info();

        let action_buttons = row![
            button(text("再生成").size(14))
                .on_press(Message::Generate)
                .padding([8, 16]),
            button(text("コピー").size(14))
                .on_press(Message::CopyCurrent)
                .padding([8, 16]),
            Space::new().width(Length::Fill),
            checkbox(self.mask_password)
                .label("マスク表示")
                .on_toggle(Message::ToggleMaskPassword)
                .size(16)
                .text_size(13),
        ]
        .spacing(10)
        .align_y(Vertical::Center);

        let strength_section = column![
            row![
                text(format!("強度: {}", label)).size(14).color(bar_color),
                Space::new().width(Length::Fill),
                text(format!("エントロピー: {:.1} bits", self.entropy_bits))
                    .size(13),
            ],
            progress_bar(0.0..=1.0, ratio)
                .girth(8)
                .style(move |theme: &Theme| progress_bar::Style {
                    background: theme.extended_palette().background.strong.color.into(),
                    bar: bar_color.into(),
                    border: iced::Border::default().rounded(4.0),
                }),
            text(crack_hint)
                .size(12)
                .style(text::secondary),
        ]
        .spacing(6);

        let result_card = container(
            column![pw_box, action_buttons, strength_section].spacing(12),
        )
        .padding(16)
        .style(card_style);

        // 3. 設定パネル
        let length_control = column![
            row![
                text("パスワード長 (4〜128文字)").size(14),
                Space::new().width(Length::Fill),
                text_input("16", &self.length_input)
                    .on_input(Message::LengthInputChanged)
                    .width(64)
                    .padding(6),
            ]
            .align_y(Vertical::Center),
            slider(4..=128, self.length, Message::LengthSliderChanged),
        ]
        .spacing(6);

        let char_types = column![
            text("文字種設定（各1文字以上を必ず含む）").size(14),
            row![
                checkbox(self.use_upper)
                    .label("英大文字 (A-Z)")
                    .on_toggle(Message::ToggleUpper)
                    .size(16)
                    .text_size(13),
                checkbox(self.use_lower)
                    .label("英小文字 (a-z)")
                    .on_toggle(Message::ToggleLower)
                    .size(16)
                    .text_size(13),
                checkbox(self.use_digits)
                    .label("数字 (0-9)")
                    .on_toggle(Message::ToggleDigits)
                    .size(16)
                    .text_size(13),
                checkbox(self.use_symbols)
                    .label("記号")
                    .on_toggle(Message::ToggleSymbols)
                    .size(16)
                    .text_size(13),
            ]
            .spacing(16),
            row![
                text("使用記号セット:").size(13),
                text_input("!@#$%^&*...", &self.custom_symbols)
                    .on_input(Message::SymbolsChanged)
                    .font(iced::Font::MONOSPACE)
                    .size(13)
                    .padding(6),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        ]
        .spacing(8);

        let exclusion_rules = column![
            text("除外・制限ルール").size(14),
            checkbox(self.exclude_ambiguous)
            .label("紛らわしい文字を除外 (0, O, o, 1, l, I, |, ', \", `)")
            .on_toggle(Message::ToggleExcludeAmbiguous)
            .size(16)
            .text_size(13),
            checkbox(self.no_consecutive_repeat)
            .label("同一文字の連続を禁止 (例: aa, 11)")
            .on_toggle(Message::ToggleNoConsecutiveRepeat)
            .size(16)
            .text_size(13),
            checkbox(self.no_sequential)
            .label("連続する英数字・キーボード連番を禁止 (例: abc, 123, qwe)")
            .on_toggle(Message::ToggleNoSequential)
            .size(16)
            .text_size(13),
            row![
                text("追加除外文字:").size(13),
                text_input("除外したい文字を入力 (例: @;:)", &self.custom_exclude)
                    .on_input(Message::CustomExcludeChanged)
                    .font(iced::Font::MONOSPACE)
                    .size(13)
                    .padding(6),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        ]
        .spacing(8);

        let settings_card = container(
            column![length_control, char_types, exclusion_rules].spacing(16),
        )
        .padding(16)
        .style(card_style);

        // 4. 履歴セクション（「再生成」ボタン押下時に記録）
        let history_header = row![
            text(format!("生成履歴 ({}/{})", self.history.len(), MAX_HISTORY)).size(14),
            Space::new().width(Length::Fill),
            checkbox(self.mask_history)
                .label("履歴をマスク表示")
                .on_toggle(Message::ToggleMaskHistory)
                .size(15)
                .text_size(12),
            button(text("すべて消去").size(12))
                .on_press(Message::ClearHistory)
                .padding([4, 10]),
        ]
        .spacing(12)
        .align_y(Vertical::Center);

        let mut history_list = column![].spacing(6);
        if self.history.is_empty() {
            history_list = history_list.push(
                text("履歴はありません（「再生成」ボタンで履歴に記録されます / アプリ終了で破棄）")
                    .size(12)
                    .style(text::secondary),
            );
        } else {
            for (idx, item) in self.history.iter().enumerate() {
                let shown_text = if self.mask_history {
                    "•".repeat(item.chars().count().min(32))
                } else {
                    item.clone()
                };

                let item_row = row![
                    text(shown_text)
                        .size(13)
                        .font(iced::Font::MONOSPACE)
                        .width(Length::Fill),
                    button(text("コピー").size(12))
                        .on_press(Message::CopyHistoryItem(idx))
                        .padding([3, 8]),
                    button(text("削除").size(12))
                        .on_press(Message::DeleteHistoryItem(idx))
                        .padding([3, 8]),
                ]
                .spacing(6)
                .align_y(Vertical::Center);

                history_list = history_list.push(item_row);
            }
        }

        let history_card = container(
            column![
                history_header,
                container(scrollable(history_list)).height(140),
            ]
            .spacing(10),
        )
        .padding(16)
        .style(card_style);

        // メインレイアウト
        let main_content = scrollable(
            container(
                column![header, result_card, settings_card, history_card]
                    .spacing(14)
                    .max_width(820),
            )
            .padding(20)
            .width(Length::Fill)
            .align_x(Horizontal::Center),
        );

        // 5. トースト通知オーバーレイ
        if let Some(toast) = &self.toast_message {
            let toast_badge = container(
                text(toast)
                    .size(14)
                    .color(Color::WHITE),
            )
            .padding([10, 20])
            .style(|_theme: &Theme| container::Style {
                background: Some(Color::from_rgba(0.15, 0.55, 0.35, 0.95).into()),
                border: iced::Border {
                    color: Color::from_rgb(0.30, 0.80, 0.55),
                    width: 1.0,
                    radius: 20.0.into(),
                },
                ..Default::default()
            });

            let overlay = container(toast_badge)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(24)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Bottom);

            stack![main_content, overlay].into()
        } else {
            main_content.into()
        }
    }
}

fn card_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        border: iced::Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}