// Interface language. The app's texts are written in English; with Vietnamese chosen, every text that
// appears in the window is replaced through the table below. A text missing here simply stays English.
// The technical log (#logBody) is never translated.
"use strict";

const VI = {
  // Header, tabs, dock
  "Multi-Speaker": "Ghép nhiều loa",
  "Settings": "Cài đặt",
  "Previous track": "Bài trước",
  "Play / pause": "Phát / tạm dừng",
  "Next track": "Bài sau",
  // My Speakers
  "Restore hidden": "Hiện lại loa đã ẩn",
  "Refresh": "Làm mới",
  "Connected": "Đã kết nối",
  "Remove speaker from list": "Bỏ loa khỏi danh sách",
  "Battery": "Pin",
  "Volume": "Âm lượng",
  "Mute": "Tắt tiếng",
  "Unmute": "Bật tiếng",
  "Muted": "Đã tắt tiếng",
  "Connect audio": "Nối âm thanh",
  "Disconnect audio": "Ngắt âm thanh",
  "On, but not connected to this PC": "Đang bật nhưng chưa nối với máy này",
  // Colours
  "Black": "Đen", "Red": "Đỏ", "Blue": "Xanh dương", "White": "Trắng", "Pink": "Hồng", "Purple": "Tím", "Sand": "Màu cát", "Turquoise": "Ngọc lam",
  // Group
  "Transmitting": "Đang phát", "transmitting": "đang phát",
  "Receiving": "Đang nhận", "receiving": "đang nhận",
  "Unknown": "Không rõ", "unknown": "không rõ",
  "Auracast on": "Auracast đang bật",
  "Auracast off": "Auracast đang tắt",
  "PartyBoost on": "PartyBoost đang bật",
  "Link speakers": "Ghép loa",
  "Unlink speakers": "Tách loa",
  "Transmit from here": "Phát từ loa này",
  "Turn on": "Bật", "Turn off": "Tắt",
  "Turn on Auracast": "Bật Auracast", "Turn off Auracast": "Tắt Auracast",
  "Turn on PartyBoost": "Bật PartyBoost", "Turn off PartyBoost": "Tắt PartyBoost", 
  "Speakers": "Các loa",
  "Play the same music on several speakers": "Phát cùng một bài trên nhiều loa",
  "not connected to this PC": "chưa nối với máy này",
  "Turn on a second Auracast speaker to link them.": "Bật thêm một loa Auracast nữa để ghép.",
  // Control & EQ
  "Firmware": "Phiên bản loa",
  "Group mode": "Trạng thái ghép",
  "Read again": "Đọc lại",
  "Connect": "Kết nối",
  "Disconnect control": "Ngắt điều khiển",
  "Charging": "Đang sạc",
  "Feedback sounds": "Âm báo",
  "Beeps on power on, power off and Bluetooth pairing": "Tiếng báo khi bật, tắt và ghép Bluetooth",
  "Speaker name": "Tên loa",
  "Rename": "Đổi tên",
  "Multi-Speaker Link": "Ghép nhiều loa",
  "This speaker is in a group and not accepting control. Press its Auracast button once to take it back.": "Loa đang ghép và không nhận điều khiển. Bấm nút Auracast trên loa một lần để điều khiển lại.",
  "Equalizer": "Bộ chỉnh âm (EQ)",
  "Reset (Flat)": "Đặt lại (phẳng)",
  "Apply to speaker": "Áp dụng cho loa",
  "Locked: press the speaker's Auracast button once": "Đang khóa: bấm nút Auracast trên loa một lần",
  "Not read from the speaker yet": "Chưa đọc được từ loa",
  "Linked: pick a preset, then press the speaker's Auracast button once": "Đang ghép: chọn một kiểu EQ, rồi bấm nút Auracast trên loa một lần",
  "Bluetooth is off": "Bluetooth đang tắt",
  "Turn it on in Windows, or plug in a Bluetooth adapter.": "Hãy bật Bluetooth trong Windows, hoặc cắm bộ thu Bluetooth.",
  "Open each speaker and turn on PartyBoost to play together.": "Mở từng loa rồi bật PartyBoost để cùng phát.",
  "These speakers cannot be linked with each other.": "Các loa này không ghép được với nhau.",
  "Turn on a second PartyBoost speaker to play together.": "Bật thêm một loa PartyBoost nữa để cùng phát.",
  "This model cannot be linked with another speaker.": "Mẫu loa này không ghép được với loa khác.",
  "Two speakers have the same name. Rename one in Windows, so that each gets its own volume.": "Có hai loa trùng tên. Hãy đổi tên một loa trong Windows để chỉnh âm lượng riêng từng loa.",
  "Ideas and bugs: please write to": "Mọi góp ý, lỗi vui lòng báo qua Gmail:",
  "Support": "Ủng hộ", "Support Aura Voice": "Ủng hộ Aura Voice", "VietQR code, Techcombank": "Mã VietQR, Techcombank",
  "Aura Voice is free. If it is useful to you, you can support its author with a transfer: scan this code with a Vietnamese banking app (VietQR).": "Aura Voice miễn phí. Nếu thấy app hữu ích, bạn có thể ủng hộ tác giả bằng cách quét mã này trong app ngân hàng (VietQR).",
  // Scenes, finding a speaker
  "Modes": "Chế độ", "Mode": "Chế độ",
  "A mode keeps the volume, the equalizer and the transmitting speaker. One click brings them back.": "Mỗi chế độ nhớ âm lượng, EQ và loa phát. Bấm một lần là các loa trở lại như lúc lưu.",
  "What are you listening to?": "Bạn đang nghe gì?",
  "Music, a film, a podcast...": "Nhạc, phim, podcast...",
  "Save mode": "Lưu chế độ",
  "Delete": "Xóa",
  "transmits": "phát", "muted": "tắt tiếng", "own equalizer": "EQ tự chỉnh",
  "Setting the mode...": "Đang chuyển chế độ...",
  "The mode is set": "Đã chuyển chế độ",
  "Mode saved": "Đã lưu chế độ",
  "Give the mode a name first.": "Bạn đặt tên cho chế độ trước nhé.",
  "Turn on a speaker first: a mode keeps what the speakers do now.": "Hãy bật loa trước: chế độ sẽ nhớ trạng thái hiện tại của loa.",
  "This mode is no longer in the list.": "Chế độ này không còn trong danh sách.",
  "Find this speaker": "Tìm loa này",
  "Plays a short sound on this speaker": "Phát một tiếng ngắn trên loa này",
  "Playing a sound...": "Đang phát tiếng tìm loa...",
  // Log, settings
  "Bluetooth log": "Nhật ký Bluetooth",
  "Close": "Đóng",
  "Language": "Ngôn ngữ",
  "Minimize to tray on close": "Thu xuống khay khi đóng cửa sổ",
  "Closes the window to save RAM and keeps only the monitor running in the background": "Đóng cửa sổ để tiết kiệm RAM, app vẫn theo dõi loa ở chế độ nền",
  "Start with Windows": "Mở cùng Windows",
  "Opens quietly in the tray at startup to monitor batteries": "Tự mở ở khay hệ thống khi khởi động máy",
  "Low battery notification": "Thông báo pin yếu",
  "Alert when battery reaches:": "Báo khi pin còn:",
  "Auto-start Auracast when both speakers connect": "Tự ghép Auracast khi hai loa kết nối",
  "Main speaker (transmits Auracast)": "Loa chính (loa phát Auracast)",
  "Speakers remember their Auracast role after power-off, and a receiver ignores the PC. Pick the speaker you play the PC on so it always transmits.": "Loa nhớ vai trò Auracast sau khi tắt, và loa nhận sẽ bỏ qua máy tính. Hãy chọn loa bạn dùng với máy để loa đó luôn là loa phát.",
  "Automatic (Windows default output)": "Tự động (đầu ra mặc định của Windows)",
  "Reconnect speakers to this PC automatically": "Tự nối lại loa với máy này",
  "Monitor headphones and other Bluetooth devices": "Theo dõi tai nghe và thiết bị Bluetooth khác",
  "Go to tray": "Thu xuống khay",
  "Test notification": "Thử thông báo",
  "Save": "Lưu",
  // Messages
  "Still working on the previous command. Try again in a moment.": "Đang xử lý lệnh trước. Bạn thử lại sau giây lát.",
  "Turning Auracast off on all speakers...": "Đang tắt Auracast trên mọi loa...",
  "Connecting to the speaker...": "Đang kết nối với loa...",
  "Speaker list refreshed": "Đã làm mới danh sách loa",
  "Reading from the speaker...": "Đang đọc từ loa...",
  "Up to date with the speaker": "Đã đọc xong từ loa",
  "The speaker is not accepting control right now": "Loa đang không nhận điều khiển",
  "Control disconnected (the music keeps playing)": "Đã ngắt điều khiển (nhạc vẫn phát)",
  "Applying equalizer...": "Đang áp dụng EQ...",
  "Equalizer applied to the speaker!": "Đã áp dụng EQ cho loa!",
  "Settings saved!": "Đã lưu cài đặt!",
  "Auracast is off on all speakers": "Đã tắt Auracast trên mọi loa",
  "This speaker is no longer in the list.": "Loa này không còn trong danh sách.",
  "Two Auracast speakers need to be on to link them.": "Cần bật hai loa Auracast để ghép.",
  "Windows did not accept the media key": "Windows không nhận phím điều khiển nhạc",
  "this speaker": "loa này",
  "The speaker": "Loa",
  // Battery popup
  "Low battery": "Pin yếu",
  "Alert test": "Thử cảnh báo",
  "Bluetooth device": "Thiết bị Bluetooth",
  "Click to open Aura Voice": "Bấm để mở Aura Voice",
  "Close alert": "Đóng thông báo",
  // The stage
  "Sound rings travel across the window": "Vòng sóng lan khắp cửa sổ",
  "Off: they stay in place and swell with the music": "Khi tắt: vòng sóng đứng tại chỗ, dày mỏng theo nhạc",
  "Listening for speakers": "Đang lắng nghe loa",
  "Turn on a speaker near this PC.": "Hãy bật một chiếc loa ở gần máy này.",
  "Every speaker is off": "Các loa đều đang tắt",
  "Turn one on and it appears here.": "Bật một loa lên là thấy ở đây.",
  "Aura Voice brings it back by itself in a few seconds.": "Aura Voice sẽ tự nối lại sau vài giây.",
  "Drag another speaker onto its neighbour to let it speak instead.": "Muốn loa kia cất tiếng thì kéo nó chạm vào loa này.",
  "Play something on this PC and both sound together.": "Mở nhạc trên máy là các loa cùng vang lên.",
  "Drag one onto the other. The one you drag speaks, the other echoes.": "Kéo loa này chạm vào loa kia. Loa bạn kéo sẽ cất tiếng, loa còn lại vọng theo.",
  "Connect the audio of at least one speaker to this PC first.": "Hãy nối âm thanh của ít nhất một loa với máy này trước.",
  "Off": "Đang tắt",
  "Waiting for sound": "Đang chờ âm thanh",
  "Playing the PC's sound": "Đang phát từ máy",
  "Connected to this PC": "Đã nối với máy này",
  "Battery not reported": "Loa chưa báo pin",
  "Open its equalizer and controls": "Mở EQ và điều khiển của loa này",
  "Volume follows the transmitting speaker and this speaker's own buttons.": "Âm lượng theo loa phát và nút trên loa này.",
  "Press the Auracast button on this speaker to bring it back to this PC.": "Bấm nút Auracast trên loa này để nối lại với máy.",
  "Log": "Nhật ký",
  "Pull the string, then apply it.": "Kéo sợi dây rồi bấm áp dụng.",
  "Changing the feedback sounds...": "Đang đổi âm báo...",
  "Renaming the speaker...": "Đang đổi tên loa...",
  "Disconnecting control...": "Đang ngắt điều khiển...",
  "Removing the speaker...": "Đang bỏ loa khỏi danh sách...",
  "Please charge it soon.": "Bạn nên sạc sớm.",
  "it does not answer over Bluetooth": "loa không trả lời qua Bluetooth",
  "it does not offer its control service right now": "loa đang không cho điều khiển",
  "it took too long": "loa trả lời quá chậm",
  "the equalizer": "EQ mới", "the name": "tên mới", "the sound setting": "cài đặt âm báo", "the change of mode": "việc đổi chế độ",
  "the command": "lệnh", "the control connection": "kết nối điều khiển",
  "its feedback sounds cannot be changed yet": "chưa đổi được âm báo của loa này",
  "this equalizer does not fit the speaker": "EQ này không hợp với loa",
  "Feedback sounds on": "Đã bật âm báo", "Feedback sounds off": "Đã tắt âm báo",
};

// Texts with a name, a number or another text inside. $1, $2... are translated themselves.
const VI_PATTERNS = [
  [/^There is room for (\d+) modes\. Delete one first\.$/, "Chỉ lưu được $1 chế độ. Bạn xóa bớt một chế độ trước nhé."],
  [/^(.+) is off$/, "$1 đang tắt"],
  [/^(.+) is not connected to this PC$/, "$1 chưa nối với máy này"],
  [/^(.+) takes its own equalizer only while the speakers are apart$/, "$1 chỉ nhận EQ tự chỉnh khi các loa đang tách rời"],
  [/^(.+) played the sound$/, "$1 vừa phát tiếng"],
  [/^The sound went to (.+)\. Linked speakers play it together\.$/, "Tiếng đã phát ra $1. Các loa đang ghép cùng phát."],
  [/^(.+) is muted\. Turn its volume up first\.$/, "$1 đang tắt tiếng. Hãy tăng âm lượng trước."],
  [/^it refused (.+)$/, "loa từ chối $1"],
  [/^it did not answer (.+)$/, "loa không trả lời về $1"],
  [/^it has no preset called (.+)$/, "loa không có kiểu EQ $1"],
  [/^(JBL [^:]+): (it .+)$/, "$1: $2"],
  [/^(.+) are on$/, "$1 đang bật"],
  [/^(.+) speaks, (.+) echo(?:es)?$/, "$1 cất tiếng, $2 vọng lại"],
  [/^(.+) cannot hear (.+) yet$/, "$1 chưa nghe thấy $2"],
  [/^(.+) is linked with (.+)$/, "$1 đã ghép với $2"],
  [/^(\d+) speakers are apart$/, "$1 loa còn tách rời"],
  [/^(.+) and (.+) are apart$/, "$1 và $2 còn tách rời"],
  [/^(.+) is alone$/, "$1 đang một mình"],
  [/^Battery (\d+%)$/, "Pin $1"],
  [/^Battery about (\d+%)$/, "Pin khoảng $1"],
  [/^The speaker plays (.+)\. It does not report the shape of a preset\.$/, "Loa đang dùng kiểu $1. Loa không báo mức từng dải của kiểu có sẵn."],
  [/^The speaker plays (.+)\.$/, "Loa đang dùng kiểu $1."],
  [/^Version (.+)$/, "Phiên bản $1"],
  [/^(Auracast|PartyBoost) on$/, "$1 đang bật"],
  [/^(.+) removed from the list$/, "Đã bỏ $1 khỏi danh sách"],
  [/^Linking speakers, (.+) transmits\.\.\.$/, "Đang ghép loa, $1 phát..."],
  [/^Speakers linked: (.+) transmits$/, "Đã ghép loa: $1 đang phát"],
  [/^Connected to (.+)$/, "Đã kết nối với $1"],
  [/^(.+) is not accepting control right now: showing what it last reported$/, "$1 đang không nhận điều khiển: hiện thông tin gần nhất"],
  [/^(.+) is not accepting control right now\. Press its Auracast button once \(or switch it off and on\), then try again\.$/, "$1 đang không nhận điều khiển. Bấm nút Auracast trên loa một lần (hoặc tắt rồi bật loa) rồi thử lại."],
  [/^Turning group mode off on (.+)\.\.\.$/, "Đang tắt ghép loa trên $1..."],
  [/^Turning (Auracast|PartyBoost) on on (.+)\.\.\.$/, "Đang bật $1 trên $2..."],
  [/^(.+) did not confirm\. Check the speaker and try again\.$/, "$1 chưa xác nhận. Bạn kiểm tra loa rồi thử lại."],
  [/^(.+) did not confirm$/, "$1 chưa xác nhận"],
  [/^(.+) is looking for a transmitting speaker$/, "$1 đang tìm loa phát"],
  [/^Applying (.+)\.\.\.$/, "Đang áp dụng $1..."],
  [/^Preset (.+) applied to the speaker!$/, "Đã áp dụng kiểu $1 cho loa!"],
  [/^(.+) saved\. Press the Auracast button on (.+) once: Aura Voice then sets it and links the speakers again\.$/, "Đã nhớ $1. Bấm nút Auracast trên $2 một lần: Aura Voice sẽ đặt EQ rồi ghép lại các loa."],
  [/^(.+): EQ (.+) is set$/, "$1: đã đặt EQ $2"],
  [/^Asked Windows to connect (.+)\.\.\.$/, "Đang nhờ Windows nối $1..."],
  [/^(.+) disconnected from this PC$/, "Đã ngắt $1 khỏi máy này"],
  [/^Renamed to (.+)\. Windows may keep the old name until you pair it again\.$/, "Đã đổi tên thành $1. Windows có thể giữ tên cũ tới khi bạn ghép đôi lại."],
  [/^(.+) is still busy with the previous command\. Try again in a moment\.$/, "$1 đang xử lý lệnh trước. Bạn thử lại sau giây lát."],
  [/^(.+) connected but did not answer\. Try again\.$/, "$1 đã kết nối nhưng không trả lời. Bạn thử lại nhé."],
  [/^(.+) keeps transmitting\. Press its Auracast button once, then link again\.$/, "$1 vẫn đang phát. Bấm nút Auracast trên loa này một lần, rồi ghép lại."],
  [/^(.+) keeps looking for another speaker instead of transmitting\. Press its Auracast button once, then link again\.$/, "$1 cứ tìm loa khác chứ không phát. Bấm nút Auracast trên loa một lần rồi ghép lại."],
  [/^(.+) did not join (.+)\. Press its Auracast button once\.$/, "$1 chưa vào nhóm của $2. Bấm nút Auracast trên loa một lần."],
  [/^The other speaker still does not hear (.+)\. Press the Auracast button on .+ once\.$/, "Loa kia vẫn chưa nghe được $1. Bấm nút Auracast trên $1 một lần."],
  [/^(.+) is not connected to this PC\. Use "Connect audio" on its card first\.$/, "$1 chưa nối với máy này. Hãy bấm “Nối âm thanh” trên thẻ của loa trước."],
  [/^(.+) is not a sound output of this PC right now \(connect it in Windows Bluetooth settings\)\.$/, "$1 hiện không phải đầu ra âm thanh của máy (hãy nối loa trong cài đặt Bluetooth của Windows)."],
  [/^No Windows sound output found for (.+)\. Pair it in Windows Bluetooth settings first\.$/, "Windows chưa có đầu ra âm thanh cho $1. Hãy ghép đôi loa trong cài đặt Bluetooth trước."],
  [/^Error removing: (.+)$/, "Không bỏ được: $1"],
  [/^Error opening speaker: (.+)$/, "Không mở được loa: $1"],
  [/^Error applying (?:preset|EQ): (.+)$/, "Không đặt được EQ: $1"],
  [/^Error syncing: (.+)$/, "Không đọc được từ loa: $1"],
  [/^Error saving settings: (.+)$/, "Không lưu được cài đặt: $1"],
  [/^Error sending notification: (.+)$/, "Không hiện được thông báo: $1"],
  [/^Error setting volume: (.+)$/, "Không chỉnh được âm lượng: $1"],
  [/^Rename failed: (.+)$/, "Không đổi được tên: $1"],
];

function translate(text) {
  const t = text.replace(/[^\S\u00a0]+/g, " ").trim();
  if (!t) return null;
  if (Object.hasOwn(VI, t)) return VI[t];
  if (t.includes(" • ")) {
    const parts = t.split(" • ");
    const out = parts.map((p) => translate(p) ?? p);
    return out.some((p, i) => p !== parts[i]) ? out.join(" • ") : null;
  }
  for (const [re, to] of VI_PATTERNS) {
    const m = t.match(re);
    if (m) return to.replace(/\$(\d)/g, (_, i) => translate(m[i]) ?? m[i]);
  }
  return null;
}

function currentLanguage() {
  return sessionStorage.getItem("language") || window.__LANG || "en";
}

// True when the window reloads itself to show another language.
function setLanguage(lang) {
  if (lang === currentLanguage()) return false;
  sessionStorage.setItem("language", lang);
  location.reload();
  return true;
}

function translateNode(node) {
  if (node.nodeType === Node.TEXT_NODE) {
    const tag = node.parentElement?.tagName;
    if (tag === "SCRIPT" || tag === "STYLE" || node.parentElement?.closest("#logBody, .own")) return;
    const vi = translate(node.data);
    if (vi !== null) node.data = node.data.match(/^\s*/)[0] + vi + node.data.match(/\s*$/)[0];
    return;
  }
  if (node.nodeType !== Node.ELEMENT_NODE) return;
  for (const name of ["title", "aria-label", "placeholder"]) {
    const vi = node.hasAttribute(name) ? translate(node.getAttribute(name)) : null;
    if (vi !== null && vi !== node.getAttribute(name)) node.setAttribute(name, vi);
  }
  node.childNodes.forEach(translateNode);
}

if (typeof document !== "undefined" && currentLanguage() === "vi") {
  document.documentElement.lang = "vi";
  translateNode(document.body);
  // Runs before the next paint, so the English text is never seen.
  new MutationObserver((changes) => {
    for (const c of changes) {
      if (c.type === "childList") c.addedNodes.forEach(translateNode);
      else if (c.type === "characterData") translateNode(c.target);
      else {
        const vi = translate(c.target.getAttribute(c.attributeName) || "");
        if (vi !== null && vi !== c.target.getAttribute(c.attributeName)) c.target.setAttribute(c.attributeName, vi);
      }
    }
  }).observe(document.body, {
    childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["title", "aria-label", "placeholder"],
  });
}

if (typeof module !== "undefined") module.exports = { translate, VI };
