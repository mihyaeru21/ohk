use super::keys;

#[derive(Debug, PartialEq, Eq)]
pub enum UD {
    Up,
    Down,
}

/// キーを離したときに実行する動作
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// キーイベントを送る
    Key(u16, UD),
    /// フォーカス中のウィンドウの IME をオン (true) / オフ (false) にする
    SetIme(bool),
}

#[derive(Debug)]
pub struct State {
    pub left_ctrl: bool,
    pub right_ctrl: bool,
    pub ohk_meta: bool,
    pub just_down_up: bool,
}

impl State {
    pub fn ctrl(&self) -> bool {
        self.left_ctrl || self.right_ctrl
    }
}

pub fn map_simply(code: u16) -> Option<u16> {
    match code {
        keys::LEFT_ALT => Some(keys::LEFT_ALT), // 自前のイベントで上書きしておかないと up を書き換えたときに押しっぱなし判定になってしまう
        keys::RIGHT_ALT => Some(keys::OHK_META), // 独自のメタキーに割り当てる
        _ => None,
    }
}

pub fn map(code: u16, state: &State) -> Option<u16> {
    // 現時点では OHK_META と一緒に使うやつしかないのでスッキリさせるために先に return しておく
    if !state.ohk_meta {
        return None;
    }

    match code {
        keys::A => Some(keys::HOME),
        keys::S => Some(keys::LEFT),
        keys::D => Some(keys::DOWN),
        keys::F => Some(keys::RIGHT),
        keys::E => Some(keys::UP),
        keys::G => Some(keys::END),
        // ThinkPad の配列風に、↑ の左右に PgUp / PgDn を置く
        keys::W => Some(keys::PAGE_UP),
        keys::R => Some(keys::PAGE_DOWN),
        _ => None,
    }
}

pub fn map_on_up(code: u16, state: &State) -> Option<Vec<Action>> {
    match code {
        // OHK_META: OHK_META のあとに IME オン
        keys::OHK_META => {
            if state.just_down_up {
                Some(vec![
                    Action::Key(keys::OHK_META, UD::Up),
                    Action::SetIme(true),
                ])
            } else {
                None
            }
        }
        // left alt: left alt のあとに IME オフ
        // undefined を挟むことでメニューにカーソルが吸われるのを抑制する（以下をパクった）
        // https://github.com/karakaram/alt-ime-ahk/blob/master/alt-ime-ahk.ahk#L110
        keys::LEFT_ALT => {
            if state.just_down_up {
                Some(vec![
                    Action::Key(keys::UNDEFINED, UD::Down),
                    Action::Key(keys::UNDEFINED, UD::Up),
                    Action::Key(keys::LEFT_ALT, UD::Up),
                    Action::SetIme(false),
                ])
            } else {
                None
            }
        }
        keys::OPEN_BRACKET => {
            if state.ctrl() {
                // ctrl-[: ctrl-[ のあとに IME オフ
                Some(vec![
                    Action::Key(keys::OPEN_BRACKET, UD::Up),
                    Action::SetIme(false),
                ])
            } else {
                None
            }
        }
        _ => None,
    }
}
