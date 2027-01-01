use crate::Language;

macro_rules! texts {
    ($($name:ident { en: $english:literal, zh_hant: $chinese:literal $(,)? })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text {
            $($name,)*
        }

        impl Text {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            pub fn in_language(self, language: Language) -> &'static str {
                match (self, language) {
                    $(
                        (Self::$name, Language::English) => $english,
                        (Self::$name, Language::TraditionalChinese) => $chinese,
                    )*
                }
            }
        }
    };
}

texts! {
    TodayInASentence {
        en: "today",
        zh_hant: "今天",
    }
    YesterdayInASentence {
        en: "yesterday",
        zh_hant: "昨天",
    }
    Today {
        en: "Today",
        zh_hant: "今天",
    }
    Yesterday {
        en: "Yesterday",
        zh_hant: "昨天",
    }
    Monday {
        en: "Monday",
        zh_hant: "星期一",
    }
    Tuesday {
        en: "Tuesday",
        zh_hant: "星期二",
    }
    Wednesday {
        en: "Wednesday",
        zh_hant: "星期三",
    }
    Thursday {
        en: "Thursday",
        zh_hant: "星期四",
    }
    Friday {
        en: "Friday",
        zh_hant: "星期五",
    }
    Saturday {
        en: "Saturday",
        zh_hant: "星期六",
    }
    Sunday {
        en: "Sunday",
        zh_hant: "星期日",
    }
    NoChats {
        en: "Your chats will appear here after you add a host",
        zh_hant: "加入主機後，聊天會出現在這裡",
    }
    NoHosts {
        en: "Watch Your Agents Work from Your Computer",
        zh_hant: "從電腦看著 Agent 工作",
    }
    WhyAddAHost {
        en: "Add a host to read chats, reply, and approve what your agents want to do.",
        zh_hant: "加入一台主機，就能看聊天、回覆，並核准 Agent 要做的事。",
    }
    AddHost {
        en: "Add Host",
        zh_hant: "新增主機",
    }
    AddHostEllipsis {
        en: "Add Host…",
        zh_hant: "新增主機…",
    }
    ShowSidebar {
        en: "Show Sidebar",
        zh_hant: "顯示側邊欄",
    }
    HideSidebar {
        en: "Hide Sidebar",
        zh_hant: "隱藏側邊欄",
    }
    ChatPanel {
        en: "Chat Panel",
        zh_hant: "聊天面板",
    }
    ChatPanelWidth {
        en: "Chat Panel Width",
        zh_hant: "聊天面板寬度",
    }
    ShowChatPanel {
        en: "Show Chat Panel",
        zh_hant: "顯示聊天面板",
    }
    HideChatPanel {
        en: "Hide Chat Panel",
        zh_hant: "隱藏聊天面板",
    }
    NoPanelWithoutAgent {
        en: "This tab only has a terminal, so there’s nothing to show here",
        zh_hant: "這個 Tab 只有終端機，這裡沒有可以顯示的內容",
    }
    UsageAndContext {
        en: "Usage & Context",
        zh_hant: "用量與 Context",
    }
    ReloadChatUsage {
        en: "Reload usage",
        zh_hant: "重新讀取用量",
    }
    CountOfTotal {
        en: "{count} of {total}",
        zh_hant: "{count}／{total}",
    }
    TokensUsed {
        en: "{count} tokens used",
        zh_hant: "已用 {count} 個 token",
    }
    ReadingContext {
        en: "Reading context…",
        zh_hant: "正在讀取 Context…",
    }
    NoContextYet {
        en: "This chat hasn’t reported context yet.",
        zh_hant: "這個聊天還沒有回報 Context。",
    }
    ContextNotRead {
        en: "Couldn’t read the context of this chat.",
        zh_hant: "讀不到這個聊天的 Context。",
    }
    NoPlanForAgent {
        en: "Plan usage isn’t available for this agent.",
        zh_hant: "這個 Agent 沒有方案用量。",
    }
    UsageNotAvailableYet {
        en: "{name} Usage Isn’t Available Yet",
        zh_hant: "還看不到 {name} 的用量",
    }
    UsageFollowsAgentSwitch {
        en: "Usage follows the agent’s switch, so there’s nothing else to approve. Turn on {name} in Agent Integration and it shows here.",
        zh_hant: "用量跟著 Agent 的開關，不用另外同意。在 Agent 整合裡打開 {name}，這裡就會顯示。",
    }
    TurnOnUsageElsewhere {
        en: "This computer can only watch {host}. Turn on {name} from a device that can make changes.",
        zh_hant: "這台電腦在 {host} 只能看。請在可以操作的裝置上打開 {name}。",
    }
    CannotReadHostUsage {
        en: "Can’t Read This Host’s Usage",
        zh_hant: "讀不到這台主機的用量",
    }
    ContextNotAffected {
        en: "Context isn’t affected.",
        zh_hant: "Context 不受影響。",
    }
    UpdateToSeeContext {
        en: "Update the Host Service to See Context",
        zh_hant: "更新主機服務，才看得到 Context",
    }
    ContextNotUpdated {
        en: "Context Hasn’t Updated",
        zh_hant: "Context 沒有更新",
    }
    ContextFrom {
        en: "From {name}",
        zh_hant: "這是 {name} 讀到的",
    }
    UpdateToSeePlanUsage {
        en: "Update the Host Service to See Plan Usage",
        zh_hant: "更新主機服務，才看得到方案用量",
    }
    UsageWaitsForHost {
        en: "Usage is read once {name} is connected.",
        zh_hant: "連上 {name} 之後就會讀取用量。",
    }
    Todos {
        en: "Todos",
        zh_hant: "待辦",
    }
    TodosDone {
        en: "{count} of {total} done",
        zh_hant: "完成 {count}／{total}",
    }
    TodoCompleted {
        en: "Completed",
        zh_hant: "已完成",
    }
    TodoInProgress {
        en: "In progress",
        zh_hant: "進行中",
    }
    TodoNotDone {
        en: "Not done",
        zh_hant: "未完成",
    }
    BackgroundAgents {
        en: "Background Agents",
        zh_hant: "背景子 Agent",
    }
    RunningCount {
        en: "{count} running",
        zh_hant: "{count} 個執行中",
    }
    RunningNow {
        en: "Running",
        zh_hant: "執行中",
    }
    LessThanAMinute {
        en: "Less than a minute",
        zh_hant: "不到 1 分鐘",
    }
    MinutesInShort {
        en: "{count} min",
        zh_hant: "{count} 分鐘",
    }
    SecondsPassed {
        en: "{count}s",
        zh_hant: "{count} 秒",
    }
    MinutesAndSecondsPassed {
        en: "{count}m {seconds}s",
        zh_hant: "{count} 分 {seconds} 秒",
    }
    HoursAndMinutesPassed {
        en: "{count}h {minutes}m",
        zh_hant: "{count} 小時 {minutes} 分",
    }
    OneBackgroundAgent {
        en: "1 background agent",
        zh_hant: "1 個背景子 Agent",
    }
    BackgroundAgentCount {
        en: "{count} background agents",
        zh_hant: "{count} 個背景子 Agent",
    }
    AgentStopped {
        en: "Stopped",
        zh_hant: "已停止",
    }
    UnnamedAgent {
        en: "Background Agent",
        zh_hant: "背景子 Agent",
    }
    StopNamed {
        en: "Stop {name}",
        zh_hant: "停止「{name}」",
    }
    StopNamedEllipsis {
        en: "Stop “{name}”…",
        zh_hant: "停止「{name}」…",
    }
    StopBackgroundAgents {
        en: "Stop Background Agent",
        zh_hant: "停止背景子 Agent",
    }
    StopAllAgents {
        en: "Stop All Subagents…",
        zh_hant: "停止全部子 Agent…",
    }
    StopAgentAsked {
        en: "Stop “{name}”?",
        zh_hant: "要停止「{name}」嗎？",
    }
    StopAgentTold {
        en: "Only this background agent stops. The chat and other work continue, and files it already changed stay as they are.",
        zh_hant: "只會停止這個背景子 Agent。聊天和其他工作會繼續，它已經改過的檔案會留著。",
    }
    StopWorkflowTold {
        en: "Only this Workflow stops. This turn, other Workflows, and background agents continue, and files it already changed stay as they are.",
        zh_hant: "只會停止這個 Workflow。這一輪、其他 Workflow 和背景子 Agent 會繼續，它已經改過的檔案會留著。",
    }
    StopOnlyAgentAsked {
        en: "Stop the Background Agent?",
        zh_hant: "要停止背景子 Agent 嗎？",
    }
    StopAllAgentsAsked {
        en: "Stop {count} Background Agents?",
        zh_hant: "要停止 {count} 個背景子 Agent 嗎？",
    }
    StopAllAgentsTold {
        en: "Every background agent of this chat stops. The chat continues, and files they already changed stay as they are.",
        zh_hant: "這個聊天的背景子 Agent 都會停止。聊天會繼續，它們已經改過的檔案會留著。",
    }
    CannotStopReadOnly {
        en: "This computer can only watch {name}, so it can’t stop work.",
        zh_hant: "這台電腦在 {name} 只能看，不能停止工作。",
    }
    HerdrToStop {
        en: "You can stop work once herdr is running on {name}.",
        zh_hant: "{name} 上的 herdr 執行後，就能停止工作。",
    }
    ReconnectToStop {
        en: "You can stop work after {name} reconnects.",
        zh_hant: "{name} 重新連線後，就能停止工作。",
    }
    UpdateToSeeAgents {
        en: "Update the Host Service to See Background Agents",
        zh_hant: "更新主機服務，才看得到背景子 Agent",
    }
    OtherWorkGoesOn {
        en: "The chat and other work continue.",
        zh_hant: "聊天和其他工作會繼續。",
    }
    OneCommandStillRuns {
        en: "1 Background Command Is Still Running",
        zh_hant: "還有 1 個背景指令在執行",
    }
    CommandsStillRun {
        en: "{count} Background Commands Are Still Running",
        zh_hant: "還有 {count} 個背景指令在執行",
    }
    CommandsMayStillRun {
        en: "Background Commands May Still Be Running",
        zh_hant: "可能還有背景指令在執行",
    }
    StopItOnHost {
        en: "Purrdr can’t stop it. Stop it on {name}.",
        zh_hant: "Purrdr 停不了它。請在 {name} 上停止。",
    }
    StopThemOnHost {
        en: "Purrdr can’t stop them. Stop them on {name}.",
        zh_hant: "Purrdr 停不了它們。請在 {name} 上停止。",
    }
    AskedAgentToStop {
        en: "Asked to Stop",
        zh_hant: "已要求停止",
    }
    AskedAgentToStopTold {
        en: "The host couldn’t confirm that it stopped.",
        zh_hant: "主機無法確認是否已停止。",
    }
    TerminalLeftOnAgent {
        en: "The Terminal Is Still on This Agent",
        zh_hant: "終端機還停在這個子 Agent",
    }
    TerminalLeftOnAgentTold {
        en: "It may or may not have stopped. Use /subagents in the terminal to go back to the main chat before you send a message.",
        zh_hant: "它可能停了，也可能沒有。傳訊息前，請先在終端機用 /subagents 切回主對話。",
    }
    AgentHadFinished {
        en: "It’s No Longer Running",
        zh_hant: "它已經不在執行",
    }
    NamedAgentHadFinished {
        en: "“{name}” Has Already Finished",
        zh_hant: "「{name}」已經結束",
    }
    AgentHadFinishedTold {
        en: "Nothing was stopped.",
        zh_hant: "沒有停止任何工作。",
    }
    CannotStopAgentHere {
        en: "Can’t Stop It from Here",
        zh_hant: "無法從這裡停止",
    }
    CannotStopAgentHereTold {
        en: "The host can’t do this for this agent. Stop it in the terminal.",
        zh_hant: "主機無法停止這種 Agent 的背景工作。請在終端機停止。",
    }
    CannotStopWorkflowHereTold {
        en: "The host can’t stop this Workflow. Stop it in the terminal.",
        zh_hant: "主機無法停止這個 Workflow。請在終端機停止。",
    }
    CannotTellAgentsApart {
        en: "Can’t Tell Which One to Stop",
        zh_hant: "分不出要停止哪一個",
    }
    CannotTellWhichIsNamed {
        en: "Can’t Tell Which One Is “{name}”",
        zh_hant: "分不出哪一個是「{name}」",
    }
    CannotTellAgentsApartTold {
        en: "Another one has the same name. Nothing was stopped.",
        zh_hant: "有另一個同名的子 Agent。沒有停止任何工作。",
    }
    CannotTellWorkflowsApartTold {
        en: "Another Workflow has the same name. Nothing was stopped.",
        zh_hant: "有另一個同名的 Workflow。沒有停止任何工作。",
    }
    AgentNotStopped {
        en: "The Background Agent Didn’t Stop",
        zh_hant: "背景子 Agent 沒有停下來",
    }
    WorkflowNotStopped {
        en: "The Workflow Didn’t Stop",
        zh_hant: "Workflow 沒有停下來",
    }
    TerminalHasDraft {
        en: "There’s unsent text in the terminal. Send or clear it, then try again.",
        zh_hant: "終端機裡有還沒送出的文字。送出或清除後，再試一次。",
    }
    AnswerBeforeStopping {
        en: "The agent is waiting for your answer. Answer it, then try again.",
        zh_hant: "Agent 正在等你回答。回答後，再試一次。",
    }
    StopItInTerminal {
        en: "The host couldn’t find it in the terminal. Stop it there.",
        zh_hant: "主機在終端機裡找不到它。請在終端機停止。",
    }
    StopSentStillRunning {
        en: "Stop was sent, but it’s still running.",
        zh_hant: "已送出停止，但它還在執行。",
    }
    StopNotSent {
        en: "Stop wasn’t sent because {name} isn’t connected.",
        zh_hant: "{name} 沒有連線，所以沒有送出停止。",
    }
    AgentStopUnsure {
        en: "Couldn’t Confirm It Stopped",
        zh_hant: "無法確認是否已停止",
    }
    AgentStopUnsureTold {
        en: "It may still be running. The real status shows after the next update.",
        zh_hant: "可能還在執行。下次更新後會顯示實際的狀態。",
    }
    Changes {
        en: "Changes",
        zh_hant: "變更",
    }
    ReloadChanges {
        en: "Reload Changes",
        zh_hant: "重新載入變更",
    }
    Comment {
        en: "Comment",
        zh_hant: "評論",
    }
    Comments {
        en: "Comments",
        zh_hant: "評論",
    }
    CommentOnLineAsk {
        en: "Comment on Line…",
        zh_hant: "在這一行寫評論…",
    }
    CommentOnThisLine {
        en: "Comment on This Line",
        zh_hant: "在這一行寫評論",
    }
    YourCommentOn {
        en: "Your Comment · Line {count}",
        zh_hant: "你的評論 · 第 {count} 行",
    }
    EditComment {
        en: "Edit Comment",
        zh_hant: "編輯評論",
    }
    DeleteComment {
        en: "Delete Comment",
        zh_hant: "刪除評論",
    }
    OneComment {
        en: "1 comment",
        zh_hant: "1 則評論",
    }
    CommentCount {
        en: "{count} comments",
        zh_hant: "{count} 則評論",
    }
    CommentsInFiles {
        en: "{comments} in {files}",
        zh_hant: "{comments}，共 {files}",
    }
    SendCommentsAsk {
        en: "Send Comments…",
        zh_hant: "送出評論…",
    }
    SendOneComment {
        en: "Send 1 Comment",
        zh_hant: "送出 1 則評論",
    }
    SendSomeComments {
        en: "Send {count} Comments",
        zh_hant: "送出 {count} 則評論",
    }
    CommentsGoTo {
        en: "They go to {agent} in “{name}” as one message.",
        zh_hant: "會合成一則訊息，傳給「{name}」的 {agent}。",
    }
    SendAsIs {
        en: "Send Anyway",
        zh_hant: "照樣送出",
    }
    CheckingLines {
        en: "Checking the diff…",
        zh_hant: "正在確認差異…",
    }
    SendingComments {
        en: "Sending the comments…",
        zh_hant: "正在送出評論…",
    }
    OneCommentedLineChanged {
        en: "The Code for 1 Comment Has Changed",
        zh_hant: "有 1 則評論的程式碼變了",
    }
    SomeCommentedLinesChanged {
        en: "The Code for {count} Comments Has Changed",
        zh_hant: "有 {count} 則評論的程式碼變了",
    }
    CommentedLinesChangedTold {
        en: "The agent changed the file again, so nothing was sent. Edit or delete that comment, or send it anyway.",
        zh_hant: "Agent 又改過檔案，還沒有送出。你可以修改或刪除那一則，或照樣送出。",
    }
    OneCommentNotChecked {
        en: "Couldn’t Check the Code for 1 Comment",
        zh_hant: "有 1 則評論的程式碼確認不了",
    }
    SomeCommentsNotChecked {
        en: "Couldn’t Check the Code for {count} Comments",
        zh_hant: "有 {count} 則評論的程式碼確認不了",
    }
    CommentsNotCheckedTold {
        en: "Nothing was sent. Try again, delete that comment, or send it anyway.",
        zh_hant: "還沒有送出。你可以再試一次、刪除那一則，或照樣送出。",
    }
    LineHasChanged {
        en: "This Line Has Changed",
        zh_hant: "這一行已經變了",
    }
    LineIsNow {
        en: "Now: {name}",
        zh_hant: "現在是：{name}",
    }
    CommentFileGone {
        en: "This File Is No Longer in the Changes",
        zh_hant: "這個檔案已經不在變更裡",
    }
    CommentFileGoneTold {
        en: "It may have been deleted, renamed or committed.",
        zh_hant: "可能已經刪除、改名或提交。",
    }
    LineNotChecked {
        en: "Couldn’t Check This Line",
        zh_hant: "無法確認這一行",
    }
    LineNotCheckedTold {
        en: "The current diff of this file couldn’t be read.",
        zh_hant: "讀不到這個檔案現在的差異。",
    }
    CommentsMayNotHaveArrived {
        en: "The Comments May Not Have Arrived",
        zh_hant: "評論可能沒有送達",
    }
    CommentsMayNotHaveArrivedTold {
        en: "Check the chat before you decide. Your comments are still here.",
        zh_hant: "請先看對話，再決定要不要重送。評論還留著。",
    }
    WatchingCannotComment {
        en: "This computer can only watch {name}. It can’t comment or stop work.",
        zh_hant: "這台電腦在 {name} 只能看，不能寫評論或停止工作。",
    }
    ReconnectToSendComments {
        en: "You can send your comments after it reconnects.",
        zh_hant: "重新連線後就能送出評論。",
    }
    CommentsForAnotherConversation {
        en: "This chat has moved on to another conversation, so these comments can’t be sent.",
        zh_hant: "這個聊天已經換成別的對話，這些評論不能送出。",
    }
    NextFile {
        en: "Next File",
        zh_hant: "下一個檔案",
    }
    PreviousFile {
        en: "Previous File",
        zh_hant: "上一個檔案",
    }
    NextChange {
        en: "Next Change",
        zh_hant: "下一處變更",
    }
    PreviousChange {
        en: "Previous Change",
        zh_hant: "上一處變更",
    }
    ChangedFiles {
        en: "Changed Files",
        zh_hant: "改過的檔案",
    }
    ShowDiff {
        en: "Show Diff",
        zh_hant: "查看差異",
    }
    CopyFileName {
        en: "Copy File Name",
        zh_hant: "拷貝檔名",
    }
    CopyPath {
        en: "Copy Path",
        zh_hant: "拷貝路徑",
    }
    ViewStep {
        en: "Open",
        zh_hant: "查看",
    }
    OpenNamed {
        en: "Open {name}",
        zh_hant: "查看「{name}」",
    }
    ReadWholeOutput {
        en: "Read Full Output",
        zh_hant: "讀取完整輸出",
    }
    ReadOutputSoFar {
        en: "Read Current Output",
        zh_hant: "讀取目前的輸出",
    }
    OutputSoFar {
        en: "Current Output",
        zh_hant: "目前的輸出",
    }
    OneLineSoFar {
        en: "Running · 1 line so far",
        zh_hant: "執行中 · 已有 1 行",
    }
    LinesSoFar {
        en: "Running · {count} lines so far",
        zh_hant: "執行中 · 已有 {count} 行",
    }
    OutputHasEnded {
        en: "Ended",
        zh_hant: "已結束",
    }
    OutputEnds {
        en: "Ended. The full output appears here when it arrives.",
        zh_hant: "已結束。完整輸出送到後會顯示在這裡。",
    }
    OutputNotNewest {
        en: "Couldn’t load the output again. This is what was read before.",
        zh_hant: "無法重新讀取輸出，這是先前讀到的內容。",
    }
    OutputBehind {
        en: "Couldn’t load the latest output. Trying again…",
        zh_hant: "讀不到最新的輸出，正在重試…",
    }
    OutputNotReadYet {
        en: "The Host Can’t Read This Output While It Runs",
        zh_hant: "主機讀不到這份執行中的輸出",
    }
    OutputNotReadYetTold {
        en: "The result appears here when it finishes.",
        zh_hant: "完成後，結果會顯示在這裡。",
    }
    LoadingOutputSoFar {
        en: "Loading the current output…",
        zh_hant: "正在讀取目前的輸出…",
    }
    OutputSoFarNotRead {
        en: "Couldn’t Load the Current Output",
        zh_hant: "讀不到目前的輸出",
    }
    LoadingWholeOutput {
        en: "Loading the full output…",
        zh_hant: "正在讀取完整輸出…",
    }
    WholeOutput {
        en: "Full Output",
        zh_hant: "完整輸出",
    }
    OneOutputLine {
        en: "1 line",
        zh_hant: "1 行",
    }
    OutputLineCount {
        en: "{count} lines",
        zh_hant: "{count} 行",
    }
    OutputCut {
        en: "Output Truncated at 20,000 Characters",
        zh_hant: "輸出超過 20,000 字，已截斷",
    }
    OutputCutTold {
        en: "This is the end of it. See the rest on the host.",
        zh_hant: "這裡是最後的部分。全部內容請到主機上看。",
    }
    OutputPartLeftOut {
        en: "Only the End of the Output Is Shown",
        zh_hant: "只顯示輸出最後的部分",
    }
    OutputIsEmpty {
        en: "This output is empty.",
        zh_hant: "這份輸出是空的。",
    }
    OutputGone {
        en: "This Output Is No Longer on the Host",
        zh_hant: "這份輸出已經不在主機上",
    }
    OutputGoneTold {
        en: "The start of it is still in the chat.",
        zh_hant: "對話裡仍看得到開頭的部分。",
    }
    OutputNotRead {
        en: "Couldn’t Load the Full Output",
        zh_hant: "讀不到完整輸出",
    }
    OutputNotReadTold {
        en: "Check the connection to the host, then try again.",
        zh_hant: "請確認和主機的連線，再試一次。",
    }
    UpdateToReadOutput {
        en: "Update the Host Service to Read the Full Output",
        zh_hant: "更新主機服務，才能讀取完整輸出",
    }
    CopyOutput {
        en: "Copy Output",
        zh_hant: "拷貝輸出",
    }
    BackgroundAgent {
        en: "Background Agent",
        zh_hant: "背景子 Agent",
    }
    Subagent {
        en: "Subagent",
        zh_hant: "子 Agent",
    }
    WorkflowRun {
        en: "Workflow",
        zh_hant: "Workflow",
    }
    WorkflowPhaseOf {
        en: "Phase {number} of {count}",
        zh_hant: "第 {number} / {count} 階段",
    }
    WorkflowPhaseAlone {
        en: "Phase {number}",
        zh_hant: "第 {number} 階段",
    }
    WorkCompleted {
        en: "Completed",
        zh_hant: "已完成",
    }
    WorkFailed {
        en: "Didn’t Finish",
        zh_hant: "沒有完成",
    }
    WorkWaits {
        en: "Waiting",
        zh_hant: "等待中",
    }
    WorkUnknown {
        en: "Status unknown",
        zh_hant: "狀態不明",
    }
    NoAgentMessagesYet {
        en: "No Messages Yet",
        zh_hant: "還沒有訊息",
    }
    NoAgentMessagesYetTold {
        en: "The subagent’s messages appear here once it starts.",
        zh_hant: "子 Agent 開始後，它的訊息會顯示在這裡。",
    }
    AgentMessagesNotHere {
        en: "This Subagent’s Messages Aren’t on This Host",
        zh_hant: "這個子 Agent 的訊息不在這台主機上",
    }
    LoadingWorkflow {
        en: "Loading the workflow…",
        zh_hant: "正在讀取 Workflow…",
    }
    WorkflowNotStarted {
        en: "No Progress Yet",
        zh_hant: "還沒有進度",
    }
    WorkflowNotStartedTold {
        en: "Its phases appear here once the workflow starts.",
        zh_hant: "Workflow 開始後，各個階段會顯示在這裡。",
    }
    WorkflowUnreadable {
        en: "Couldn’t Load This Workflow",
        zh_hant: "讀不到這個 Workflow",
    }
    UpdateToSeeWorkflow {
        en: "Update the Host Service to See Workflows",
        zh_hant: "更新主機服務，才看得到 Workflow 的進度",
    }
    WorkflowBehind {
        en: "Couldn’t load the latest progress. Trying again…",
        zh_hant: "讀不到最新的進度，正在重試…",
    }
    RawWorkflow {
        en: "Raw Workflow Data",
        zh_hant: "Workflow 原文",
    }
    WorkflowLog {
        en: "Log",
        zh_hant: "紀錄",
    }
    OneSubagent {
        en: "1 subagent",
        zh_hant: "1 個子 Agent",
    }
    SubagentCount {
        en: "{count} subagents",
        zh_hant: "{count} 個子 Agent",
    }
    StopEllipsis {
        en: "Stop…",
        zh_hant: "停止…",
    }
    BackToChat {
        en: "Back to Chat",
        zh_hant: "返回對話",
    }
    Diff {
        en: "Diff",
        zh_hant: "差異",
    }
    FileAdded {
        en: "Added",
        zh_hant: "新增",
    }
    FileUntracked {
        en: "Untracked",
        zh_hant: "未追蹤",
    }
    FileModified {
        en: "Modified",
        zh_hant: "修改",
    }
    FileDeleted {
        en: "Deleted",
        zh_hant: "刪除",
    }
    FileRenamed {
        en: "Renamed",
        zh_hant: "改名",
    }
    FileRenamedFrom {
        en: "Renamed · was {name}",
        zh_hant: "改名 · 原本是 {name}",
    }
    FileChanged {
        en: "Changed",
        zh_hant: "已變更",
    }
    LinesAddedAndDeleted {
        en: "{added} lines added, {deleted} deleted",
        zh_hant: "新增 {added} 行、刪除 {deleted} 行",
    }
    OneLineAddedAndDeleted {
        en: "1 line added, {deleted} deleted",
        zh_hant: "新增 1 行、刪除 {deleted} 行",
    }
    LinesAdded {
        en: "{count} lines added",
        zh_hant: "新增 {count} 行",
    }
    OneLineAdded {
        en: "1 line added",
        zh_hant: "新增 1 行",
    }
    LinesDeleted {
        en: "{count} lines deleted",
        zh_hant: "刪除 {count} 行",
    }
    OneLineDeleted {
        en: "1 line deleted",
        zh_hant: "刪除 1 行",
    }
    LineNumbered {
        en: "Line {count}",
        zh_hant: "第 {count} 行",
    }
    LineAdded {
        en: "Added",
        zh_hant: "新增",
    }
    LineDeleted {
        en: "Deleted",
        zh_hant: "刪除",
    }
    LineUnchanged {
        en: "Unchanged",
        zh_hant: "沒有變",
    }
    ChangedFileCount {
        en: "{count} files",
        zh_hant: "{count} 個檔案",
    }
    OneChangedFile {
        en: "1 file",
        zh_hant: "1 個檔案",
    }
    ChangesIncomplete {
        en: "Some new files may be missing from this list.",
        zh_hant: "可能還有新檔沒有列出來。",
    }
    LoadingChanges {
        en: "Loading changes…",
        zh_hant: "正在讀取變更…",
    }
    NoChanges {
        en: "No Changes",
        zh_hant: "沒有變更",
    }
    NotGitFolder {
        en: "Not a Git Folder",
        zh_hant: "不是 Git 資料夾",
    }
    NotGitFolderTold {
        en: "This folder isn’t tracked by git, so there are no changes to show.",
        zh_hant: "這個資料夾沒有被 git 追蹤，所以沒有變更可看。",
    }
    ChangesUnreadable {
        en: "Couldn’t Load Changes",
        zh_hant: "讀不到變更",
    }
    ChangesLineLost {
        en: "The connection dropped.",
        zh_hant: "連線中斷了。",
    }
    ChangesFailed {
        en: "The host couldn’t read them. Try again later.",
        zh_hant: "主機讀不到。請稍後再試。",
    }
    ChangesFolderUnknown {
        en: "The host doesn’t know which folder the agent works in yet. Try again once it starts.",
        zh_hant: "主機還不知道 Agent 在哪個資料夾工作。等它開始後，再試一次。",
    }
    ChangesChatChanged {
        en: "The agent is no longer in this tab.",
        zh_hant: "Agent 已經不在這個 Tab 裡。",
    }
    AgentMovedFolder {
        en: "The Agent Moved to Another Folder",
        zh_hant: "Agent 已換到別的資料夾",
    }
    AgentMovedFolderTold {
        en: "Reload to see the changes in the new folder.",
        zh_hant: "重新載入後，會顯示新資料夾的變更。",
    }
    ReloadShort {
        en: "Reload",
        zh_hant: "重新載入",
    }
    UpdateToSeeChanges {
        en: "Update the Host Service to See Changes",
        zh_hant: "更新主機服務，才能查看變更",
    }
    DiffTooLarge {
        en: "Diff Too Large",
        zh_hant: "差異太大",
    }
    DiffTooLargeTold {
        en: "There’s too much to show here. Look at it on the host.",
        zh_hant: "內容太多，無法在這裡顯示。請在主機上看。",
    }
    DiffTooLargeLines {
        en: "Lines added: {added}. Lines removed: {deleted}. That’s too much to show here. Look at it on the host.",
        zh_hant: "增加 {added} 行、刪除 {deleted} 行。內容太多，無法在這裡顯示。請在主機上看。",
    }
    DiffTooLargeSize {
        en: "The host didn’t count the changed lines. Look at it on the host.",
        zh_hant: "主機沒有計算改了幾行。請在主機上看。",
    }
    ChangedFileSize {
        en: "This file is {size}.",
        zh_hant: "這個檔案有 {size}。",
    }
    BinaryFile {
        en: "Binary File",
        zh_hant: "二進位檔案",
    }
    BinaryFileTold {
        en: "This file isn’t text, so there’s no diff to show.",
        zh_hant: "這個檔案不是文字，沒有差異可以顯示。",
    }
    FileWithheld {
        en: "This File Isn’t Shown",
        zh_hant: "這個檔案不顯示內容",
    }
    FileWithheldTold {
        en: "Files that may hold credentials aren’t read.",
        zh_hant: "可能含有憑證的檔案不讀取。",
    }
    NoTextChanges {
        en: "No Text Changes",
        zh_hant: "沒有文字變更",
    }
    RenamedFromTo {
        en: "Renamed from {from} to {to}.",
        zh_hant: "從 {from} 改名為 {to}。",
    }
    NoTextChangesTold {
        en: "The contents are the same.",
        zh_hant: "內容沒有不同。",
    }
    DiffUnreadable {
        en: "Can’t Show This Diff",
        zh_hant: "無法顯示這個差異",
    }
    DiffUnreadableTold {
        en: "This version of Purrdr can’t read what the host sent.",
        zh_hant: "這個版本的 Purrdr 看不懂主機給的內容。",
    }
    FileNoLongerChanged {
        en: "No Longer Changed",
        zh_hant: "這個檔案已經沒有變更",
    }
    FileNoLongerChangedTold {
        en: "It’s now the same as the last commit.",
        zh_hant: "它現在和最後一次 commit 一樣。",
    }
    DiffNotLoaded {
        en: "Couldn’t Load the Diff",
        zh_hant: "讀不到差異",
    }
    LoadingDiff {
        en: "Loading diff…",
        zh_hant: "正在讀取差異…",
    }
    DiffNotNewest {
        en: "Couldn’t Load the Diff Again",
        zh_hant: "無法重新讀取差異",
    }
    FileChangedAgain {
        en: "This File Has Changed Again",
        zh_hant: "這個檔案又改過了",
    }
    DiffFrom {
        en: "You’re looking at the diff from {name}.",
        zh_hant: "你看到的是 {name} 的差異。",
    }
    Back {
        en: "Back",
        zh_hant: "返回",
    }
    General {
        en: "General",
        zh_hant: "一般",
    }
    Appearance {
        en: "Appearance",
        zh_hant: "外觀",
    }
    About {
        en: "About",
        zh_hant: "關於",
    }
    Language {
        en: "Language",
        zh_hant: "語言",
    }
    FollowSystem {
        en: "Same as System",
        zh_hant: "跟隨系統",
    }
    Light {
        en: "Light",
        zh_hant: "淺色",
    }
    Dark {
        en: "Dark",
        zh_hant: "深色",
    }
    Version {
        en: "Version",
        zh_hant: "版本",
    }
    ThirdPartyLicenses {
        en: "Third-Party Licenses",
        zh_hant: "第三方授權",
    }
    SettingsNotSaved {
        en: "Your changes work for now, but couldn’t be saved. They will be gone the next time you open Purrdr.",
        zh_hant: "更改已經生效，但沒有存起來。下次開啟 Purrdr 時會恢復原本的設定。",
    }
    Menu {
        en: "Menu",
        zh_hant: "選單",
    }
    AboutPurrdr {
        en: "About Purrdr",
        zh_hant: "關於 Purrdr",
    }
    OpenSettings {
        en: "Settings…",
        zh_hant: "設定…",
    }
    CheckForUpdates {
        en: "Check for Updates",
        zh_hant: "檢查更新",
    }
    CheckForUpdatesOnMac {
        en: "Check for Updates…",
        zh_hant: "檢查更新…",
    }
    CheckingForUpdates {
        en: "Checking for Updates…",
        zh_hant: "正在檢查更新…",
    }
    CheckEveryDay {
        en: "Check for updates automatically",
        zh_hant: "自動檢查更新",
    }
    HowCheckingWorks {
        en: "Checks GitHub once a day. None of your data is sent.",
        zh_hant: "每天連到 GitHub 查一次有沒有新版，不會送出你的資料。",
    }
    NewVersionAvailable {
        en: "Version {name} Is Available",
        zh_hant: "有新版 {name}",
    }
    YouHaveVersion {
        en: "You have {name}.",
        zh_hant: "你目前使用 {name}。",
    }
    WhatsNew {
        en: "What’s New",
        zh_hant: "更新內容",
    }
    Download {
        en: "Download",
        zh_hant: "下載",
    }
    UpToDate {
        en: "You’re Up to Date",
        zh_hant: "已是最新版本",
    }
    LatestVersion {
        en: "Purrdr {name} is the latest version.",
        zh_hant: "Purrdr {name} 是目前最新的版本。",
    }
    Ok {
        en: "OK",
        zh_hant: "好",
    }
    CannotCheckForUpdates {
        en: "Couldn’t Check for Updates",
        zh_hant: "無法檢查更新",
    }
    GitHubUnreachable {
        en: "Can’t reach GitHub. Make sure this computer is online, then try again.",
        zh_hant: "連不上 GitHub。請確認這台電腦已連上網路，再試一次。",
    }
    GitHubBusy {
        en: "GitHub has had too many requests from this network. Try again in an hour.",
        zh_hant: "這個網路向 GitHub 查詢太多次，暫時不能再查。請一小時後再試一次。",
    }
    GitHubUnreadable {
        en: "GitHub isn’t answering properly right now. Try again later.",
        zh_hant: "GitHub 現在無法正常回應。請稍後再試一次。",
    }
    OpenPurrdr {
        en: "Open Purrdr",
        zh_hant: "開啟 Purrdr",
    }
    OpenPurrdrOnMac {
        en: "Open Purrdr",
        zh_hant: "打開 Purrdr",
    }
    Settings {
        en: "Settings",
        zh_hant: "設定",
    }
    Services {
        en: "Services",
        zh_hant: "服務",
    }
    HidePurrdr {
        en: "Hide Purrdr",
        zh_hant: "隱藏 Purrdr",
    }
    HideOthers {
        en: "Hide Others",
        zh_hant: "隱藏其他",
    }
    ShowAll {
        en: "Show All",
        zh_hant: "顯示全部",
    }
    Quit {
        en: "Quit Purrdr",
        zh_hant: "結束 Purrdr",
    }
    EditMenu {
        en: "Edit",
        zh_hant: "編輯",
    }
    Undo {
        en: "Undo",
        zh_hant: "復原",
    }
    Redo {
        en: "Redo",
        zh_hant: "重做",
    }
    Cut {
        en: "Cut",
        zh_hant: "剪下",
    }
    SelectAll {
        en: "Select All",
        zh_hant: "全選",
    }
    HelpMenu {
        en: "Help",
        zh_hant: "輔助說明",
    }
    PurrdrHelp {
        en: "Purrdr Help",
        zh_hant: "使用說明",
    }
    PurrdrHelpOnMac {
        en: "Purrdr Help",
        zh_hant: "Purrdr 輔助說明",
    }
    ReportProblem {
        en: "Report a Problem…",
        zh_hant: "回報問題…",
    }
    ContactSupport {
        en: "Contact Support…",
        zh_hant: "聯絡支援…",
    }
    PrivacyPolicy {
        en: "Privacy Policy",
        zh_hant: "隱私權政策",
    }
    PrivacyPolicyEllipsis {
        en: "Privacy Policy…",
        zh_hant: "隱私權政策…",
    }
    ThirdPartyLicensesEllipsis {
        en: "Third-Party Licenses…",
        zh_hant: "第三方授權…",
    }
    OpensInBrowser {
        en: "Opens in Browser",
        zh_hant: "用瀏覽器開啟",
    }
    CopyVersion {
        en: "Copy Version",
        zh_hant: "拷貝版本",
    }
    CannotOpenWebPage {
        en: "Couldn’t Open the Web Page",
        zh_hant: "打不開網頁",
    }
    OpenItYourself {
        en: "Open this address in a browser: {name}",
        zh_hant: "請用瀏覽器打開這個網址：{name}",
    }
    FileMenu {
        en: "File",
        zh_hant: "檔案",
    }
    CloseWindow {
        en: "Close Window",
        zh_hant: "關閉視窗",
    }
    ViewMenu {
        en: "View",
        zh_hant: "顯示方式",
    }
    EnterFullScreen {
        en: "Enter Full Screen",
        zh_hant: "進入全螢幕",
    }
    ExitFullScreen {
        en: "Exit Full Screen",
        zh_hant: "離開全螢幕",
    }
    WindowMenu {
        en: "Window",
        zh_hant: "視窗",
    }
    Minimize {
        en: "Minimize",
        zh_hant: "縮到最小",
    }
    Zoom {
        en: "Zoom",
        zh_hant: "縮放",
    }
    BringAllToFront {
        en: "Bring All to Front",
        zh_hant: "全部移到最前面",
    }
    OpenInNewWindow {
        en: "Open in New Window",
        zh_hant: "在新視窗中打開",
    }
    OpenInNewWindowOffMac {
        en: "Open in New Window",
        zh_hant: "在新視窗中開啟",
    }
    ChatTabWasClosed {
        en: "This Chat’s Tab Was Closed",
        zh_hant: "這個聊天的 Tab 已經關閉",
    }
    ChatHistoryStays {
        en: "Chat history stays on {name}.",
        zh_hant: "聊天紀錄仍留在 {name} 上。",
    }
    HostWasRemoved {
        en: "{name} Was Removed from This Computer",
        zh_hant: "{name} 已經從這台電腦移除",
    }
    AddHostToOpenChats {
        en: "Add the host again to open its chats.",
        zh_hant: "重新加入這台主機，就能再打開聊天。",
    }
    Host {
        en: "Host",
        zh_hant: "主機",
    }
    Hosts {
        en: "Hosts",
        zh_hant: "主機",
    }
    Notifications {
        en: "Notifications",
        zh_hant: "通知",
    }
    HowNotificationsWork {
        en: "Get notified on this computer when an agent needs you. This doesn’t change the settings on your phone.",
        zh_hant: "Agent 需要你時，在這台電腦通知你。只影響這台電腦，不會改手機的設定。",
    }
    NotificationSound {
        en: "Sound",
        zh_hant: "提示音",
    }
    OnlyNeedsYouHasSound {
        en: "Only Needs You notifications make a sound",
        zh_hant: "只有「需要你」的通知有聲音",
    }
    NoNotificationSound {
        en: "Notifications on this system don’t support sounds, so there’s no sound.",
        zh_hant: "這個系統的通知不支援聲音，所以沒有提示音。",
    }
    ShowMessageInNotifications {
        en: "Show message in notifications",
        zh_hant: "通知帶內容",
    }
    HowMessagesInNotificationsWork {
        en: "Adds the start of the last message. Hidden if it may have a password or key.",
        zh_hant: "多顯示最後一句的開頭。看起來有密碼或金鑰時不顯示。",
    }
    AskAboutNotifications {
        en: "Turn On Notifications?",
        zh_hant: "要開啟通知嗎？",
    }
    WhyNotifications {
        en: "This computer notifies you when an agent needs your approval or answer. Click a notification to open that chat.",
        zh_hant: "Agent 需要你核准或回答時，這台電腦會通知你。點通知就能打開那個聊天。",
    }
    WhyNotificationsOnMac {
        en: "This computer notifies you when an agent needs your approval or answer. Click a notification to open that chat. After you choose Turn On, macOS asks whether to allow notifications.",
        zh_hant: "Agent 需要你核准或回答時，這台電腦會通知你。點通知就能打開那個聊天。按「開啟」後，macOS 會詢問是否允許通知。",
    }
    NotNow {
        en: "Not Now",
        zh_hant: "稍後",
    }
    TurnOn {
        en: "Turn On",
        zh_hant: "開啟",
    }
    ChangeNotificationsLater {
        en: "You can change this later in Settings, under Notifications.",
        zh_hant: "之後可以在「設定」的「通知」更改。",
    }
    NotificationsBlocked {
        en: "Your System Is Blocking Purrdr Notifications",
        zh_hant: "系統擋掉了 Purrdr 的通知",
    }
    BlockedByMac {
        en: "Notifications for Purrdr are turned off in macOS System Settings, so you won’t get any. Allow them there.",
        zh_hant: "macOS 的「系統設定」裡關閉了 Purrdr 的通知，所以你收不到。請到那裡允許 Purrdr 通知。",
    }
    BlockedByWindows {
        en: "Either Purrdr’s notifications or all notifications are turned off in Windows, so you won’t get any. Check both in Windows Settings. If you can’t change them, they’re managed by your organization.",
        zh_hant: "Windows 關閉了 Purrdr 的通知，或關閉了全部程式的通知，所以你收不到。請到 Windows 的「設定」確認兩個都開著。如果不能更改，是由管理這台電腦的單位設定的。",
    }
    NotGettingNotifications {
        en: "Not Getting Notifications?",
        zh_hant: "收不到通知？",
    }
    MayBeBlocked {
        en: "Purrdr can’t tell whether this system is blocking its notifications. Check that they’re allowed in system settings.",
        zh_hant: "Purrdr 在這個系統上看不到通知有沒有被擋。請到系統設定，確認已允許 Purrdr 通知。",
    }
    OpenMacSettings {
        en: "Open System Settings…",
        zh_hant: "打開「系統設定」…",
    }
    OpenWindowsSettings {
        en: "Open Windows Settings",
        zh_hant: "開啟 Windows 設定",
    }
    OpenLinuxSettings {
        en: "Open System Settings",
        zh_hant: "開啟系統設定",
    }
    EachHost {
        en: "Each Host",
        zh_hant: "每台主機",
    }
    WhenAnAgentNeedsYou {
        en: "An agent is waiting for your approval or answer",
        zh_hant: "Agent 等你核准或回答",
    }
    WhenAnAgentIsDone {
        en: "An agent finished its work",
        zh_hant: "Agent 做完工作",
    }
    StillWaitingForYou {
        en: "Still Waiting for You",
        zh_hant: "仍在等你",
    }
    WhenAnAgentStillWaits {
        en: "A reminder when an agent has waited a while",
        zh_hant: "Agent 等你一陣子了，再提醒一次",
    }
    HostServiceHasUpdate {
        en: "Host service update",
        zh_hant: "主機服務有新版",
    }
    ClickOpensHostService {
        en: "Click it to open Host Service",
        zh_hant: "點通知會打開主機服務",
    }
    UpdateAvailableForHost {
        en: "Update Available for {name}",
        zh_hant: "{name} 的主機服務有新版",
    }
    ServiceCanBeUpdated {
        en: "Host service {from} can be updated to {to}.",
        zh_hant: "可以從 {from} 更新到 {to}。",
    }
    ServiceOnHostNotUpdated {
        en: "Host Service on {name} Wasn’t Updated",
        zh_hant: "{name} 的主機服務沒有更新",
    }
    ServiceKeepsWorking {
        en: "It’s still {version} and keeps working.",
        zh_hant: "還是 {version}，可以繼續使用。",
    }
    UpdateCheckFailed {
        en: "It couldn’t look for a new version.",
        zh_hant: "查不到新版。",
    }
    UpdateCheckLimited {
        en: "GitHub limits how often it can look for a new version.",
        zh_hant: "GitHub 限制了查詢新版的次數。",
    }
    UpdateDownloadFailed {
        en: "The download failed.",
        zh_hant: "下載失敗。",
    }
    UpdateDownloadWrong {
        en: "The download wasn’t right, so it wasn’t installed.",
        zh_hant: "下載的檔案不對，所以沒有安裝。",
    }
    UpdateInstallFailed {
        en: "The installation failed.",
        zh_hant: "安裝失敗。",
    }
    NewVersionDidNotStart {
        en: "The new version didn’t start.",
        zh_hant: "新版沒有啟動成功。",
    }
    PlanUsageRunningLow {
        en: "Plan usage running low",
        zh_hant: "方案用量快用完",
    }
    WhenPlanUsageRunsLow {
        en: "At 80% and at 95%. Checked every 15 minutes, only while Purrdr is open.",
        zh_hant: "用到 80% 和 95% 時各通知一次。只在 Purrdr 開著時檢查，每 15 分鐘一次。",
    }
    WhenSomeHostsCannotReadUsage {
        en: "At 80% and at 95%. Checked every 15 minutes, only while Purrdr is open. The host service on {name} is too old to report usage.",
        zh_hant: "用到 80% 和 95% 時各通知一次。只在 Purrdr 開著時檢查，每 15 分鐘一次。{name} 的主機服務太舊，讀不到用量。",
    }
    PlanUsageIsAt {
        en: "{name} Usage Is at {percent}%",
        zh_hant: "{name} 用量已用 {percent}%",
    }
    FiveHourUsage {
        en: "5-hour usage",
        zh_hant: "5 小時用量",
    }
    SevenDayUsage {
        en: "7-day usage",
        zh_hant: "7 天用量",
    }
    OneMonthUsage {
        en: "1-month usage",
        zh_hant: "1 個月用量",
    }
    ResetsTodayAt {
        en: "{usage}. Resets at {when}.",
        zh_hant: "{usage}，{when} 重設。",
    }
    ResetsLater {
        en: "{usage}. Resets {when}.",
        zh_hant: "{usage}，{when} 重設。",
    }
    UpdateServiceToUseThese {
        en: "Update the host service to use these.",
        zh_hant: "更新主機服務後才能使用。",
    }
    CheckNotifications {
        en: "Check that this computer gets notifications",
        zh_hant: "確認這台電腦收得到通知",
    }
    SendTestNotification {
        en: "Send Test Notification",
        zh_hant: "傳送測試通知",
    }
    TestNotification {
        en: "Test Notification",
        zh_hant: "測試通知",
    }
    NotificationsWork {
        en: "If you can see this, notifications work.",
        zh_hant: "看得到這則通知，就表示設定正確。",
    }
    HostOfflineAndBack {
        en: "Host offline and back online",
        zh_hant: "主機離線與恢復",
    }
    WhenAHostIsOffline {
        en: "After 15 minutes offline, and when it reconnects",
        zh_hant: "離線滿 15 分鐘，以及之後恢復連線",
    }
    InBackground {
        en: "Running in the Background",
        zh_hant: "在背景執行",
    }
    StillRunning {
        en: "Purrdr Is Still Running",
        zh_hant: "Purrdr 仍在執行",
    }
    HowToQuit {
        en: "Purrdr stays in the system tray after you close the window. To quit, right-click the Purrdr icon in the system tray and choose Quit Purrdr.",
        zh_hant: "關閉視窗後，Purrdr 會留在系統匣。要完全結束，請在系統匣的 Purrdr 圖示上按右鍵，選「結束 Purrdr」。",
    }
    WhereTheIconIs {
        en: "If you don’t see the icon, click ^ on the taskbar, then drag the icon onto the taskbar.",
        zh_hant: "看不到圖示時，按工作列的「^」，把圖示拖到工作列上。",
    }
    NoTray {
        en: "This Desktop Has No System Tray",
        zh_hant: "這個桌面環境沒有系統匣",
    }
    ClosingQuits {
        en: "Closing the main window quits Purrdr, and notifications stop. To keep getting them, minimize the window instead of closing it.",
        zh_hant: "關閉主視窗時，Purrdr 會直接結束，之後就收不到通知。想繼續收到通知，請把視窗縮到最小，不要關閉。",
    }
    OpenAtLoginOnMac {
        en: "Open at login",
        zh_hant: "在登入時打開",
    }
    OpenAtLogin {
        en: "Open at login",
        zh_hant: "登入時自動啟動",
    }
    OpenPurrdrAtLoginOnMac {
        en: "Open Purrdr at login",
        zh_hant: "在登入時打開 Purrdr",
    }
    OpenPurrdrAtLogin {
        en: "Open Purrdr at login",
        zh_hant: "登入時自動啟動 Purrdr",
    }
    WillRunInMenuBar {
        en: "After you log in, Purrdr runs in the menu bar without opening a window.",
        zh_hant: "登入這台電腦後，Purrdr 在選單列執行，不會打開主視窗。",
    }
    WillRunInDock {
        en: "After you log in, Purrdr runs without opening a window. Open it from the Dock.",
        zh_hant: "登入這台電腦後，Purrdr 會在背景執行，不會打開主視窗。可以從 Dock 打開。",
    }
    WillRunInTray {
        en: "After you log in, Purrdr runs in the system tray without opening a window.",
        zh_hant: "登入這台電腦後，Purrdr 在系統匣執行，不會打開主視窗。",
    }
    WillOpenItsWindow {
        en: "After you log in, Purrdr opens its main window, because there is no system tray here.",
        zh_hant: "登入這台電腦後，Purrdr 會打開主視窗，因為這裡沒有系統匣。",
    }
    StartsInMenuBar {
        en: "Starts in the menu bar without opening the main window.",
        zh_hant: "啟動後只出現在選單列，不會打開主視窗。",
    }
    StartsInDock {
        en: "Starts without opening the main window. Open it from the Dock.",
        zh_hant: "啟動後不會打開主視窗，可以從 Dock 打開。",
    }
    StartsInTray {
        en: "Starts in the system tray without opening the main window.",
        zh_hant: "啟動後只出現在系統匣，不會打開主視窗。",
    }
    StartsWithWindow {
        en: "Opens the main window, because there is no system tray here.",
        zh_hant: "啟動後會打開主視窗，因為這裡沒有系統匣。",
    }
    AllowAtLogin {
        en: "Not on yet. In System Settings, go to General > Login Items and allow Purrdr.",
        zh_hant: "還沒開啟。請到「系統設定」的「一般 > 登入項目」允許 Purrdr。",
    }
    MoveToApplications {
        en: "To use this, move Purrdr to the Applications folder, then open it from there.",
        zh_hant: "要使用這個功能，請先把 Purrdr 移到「應用程式」，再從那裡打開。",
    }
    NotOpeningAtLogin {
        en: "Couldn’t turn this on. Try again.",
        zh_hant: "沒辦法開啟，請再試一次。",
    }
    StillOpeningAtLogin {
        en: "Couldn’t turn this off. Try again.",
        zh_hant: "沒辦法關閉，請再試一次。",
    }
    ShowInMenuBar {
        en: "Show in menu bar",
        zh_hant: "在選單列中顯示",
    }
    StillInTheDock {
        en: "If hidden, you can still open Purrdr from the Dock.",
        zh_hant: "隱藏後，仍可從 Dock 打開 Purrdr。",
    }
    ShowDockNumber {
        en: "Show number on Dock icon",
        zh_hant: "在 Dock 圖示顯示數字",
    }
    WhatTheDockNumberIs {
        en: "Chats that need you or are unread. Shown even when notifications are off.",
        zh_hant: "需要你和未讀的聊天數。沒有開啟通知時也會顯示。",
    }
    DockNumberBlocked {
        en: "The Dock Number Isn’t Showing",
        zh_hant: "Dock 圖示沒有顯示數字",
    }
    HowToAllowBadges {
        en: "macOS isn’t allowing badges for Purrdr. In System Settings, allow notifications for Purrdr and turn on “Badge application icon”.",
        zh_hant: "macOS 沒有允許 Purrdr 的標記。請到「系統設定」允許 Purrdr 的通知，並打開「標記應用程式圖像」。",
    }
    Copy {
        en: "Copy",
        zh_hant: "拷貝",
    }
    CopyCommandInStep {
        en: "Copy the command in step {step}",
        zh_hant: "拷貝第 {step} 步的指令",
    }
    CopyCommandFor {
        en: "Copy the command for {name}",
        zh_hant: "拷貝 {name}的指令",
    }
    Copied {
        en: "Copied",
        zh_hant: "已拷貝",
    }
    Cancel {
        en: "Cancel",
        zh_hant: "取消",
    }
    Continue {
        en: "Continue",
        zh_hant: "繼續",
    }
    RunOnHost {
        en: "On the host, open a terminal and run:",
        zh_hant: "在主機打開終端機，執行：",
    }
    PasteTheLink {
        en: "Copy the whole link. It is on a line of its own and starts with purrdr. Paste it here:",
        zh_hant: "拷貝整個連結（自成一行，開頭是 purrdr），貼在這裡：",
    }
    ThisComputer {
        en: "This Computer",
        zh_hant: "這台電腦",
    }
    WhatJoiningDoes {
        en: "Purrdr will use the host service on this computer. You can read the chats here, reply, and use the terminal. No link or code needed.",
        zh_hant: "Purrdr 會使用這台電腦上的主機服務。加入後可以看這裡的聊天、回覆，也能操作終端機。不需要連結或驗證碼。",
    }
    Join {
        en: "Add",
        zh_hant: "加入",
    }
    JoinThisComputer {
        en: "Add This Computer",
        zh_hant: "加入這台電腦",
    }
    HostServiceStopped {
        en: "The host service on this computer isn’t running. To start it, open a terminal and run this. Then come back and check again.",
        zh_hant: "這台電腦的主機服務沒有在執行。要啟動它，請打開終端機，執行這個指令，再回來重新檢查。",
    }
    CheckAgain {
        en: "Check Again",
        zh_hant: "重新檢查",
    }
    Checking {
        en: "Checking…",
        zh_hant: "正在檢查…",
    }
    OrAnotherComputer {
        en: "To add another computer:",
        zh_hant: "要加入另一台電腦：",
    }
    PasteLink {
        en: "Paste Link",
        zh_hant: "貼上連結",
    }
    AddHostWithLink {
        en: "Add Host with Link",
        zh_hant: "用連結新增主機",
    }
    LinkFilledThisIn {
        en: "The pairing link you opened filled in the details below.",
        zh_hant: "你打開的配對連結已經填好下面的內容。",
    }
    ConnectsWhenAdded {
        en: "Purrdr hasn’t connected yet. It connects only when you click Add.",
        zh_hant: "Purrdr 還沒有連線，按「加入」才會連線。",
    }
    RelayIfUnreachable {
        en: "Use Relay If It Can’t Connect",
        zh_hant: "連不到時改用中繼",
    }
    RelayAllowed {
        en: "Allowed",
        zh_hant: "可以",
    }
    RelayNotOffered {
        en: "Not Available",
        zh_hant: "沒有提供",
    }
    OnlyOverRelay {
        en: "Relay Service Only",
        zh_hant: "只用中繼服務",
    }
    AddOnlyYourHosts {
        en: "Add Only Your Own Hosts",
        zh_hant: "只加入你自己的主機",
    }
    AddOnlyYourHostsNext {
        en: "If you didn’t create this link yourself, click Cancel.",
        zh_hant: "如果不是你自己產生的連結，請按「取消」。",
    }
    LinkNotUnderstood {
        en: "Can’t Open This Link",
        zh_hant: "看不懂這個連結",
    }
    LinkNotUnderstoodNext {
        en: "Purrdr can’t open this link, so it was ignored. Nothing was changed. If it’s a pairing link, create a new one on the host.",
        zh_hant: "Purrdr 打不開這個連結，已經略過，沒有任何改變。如果是配對連結，請在主機上重新產生一個。",
    }
    LinkedChatNotFound {
        en: "Can’t Find This Chat",
        zh_hant: "找不到這個聊天",
    }
    LinkedChatNotFoundNext {
        en: "The chat was closed, or it’s on a host you haven’t added.",
        zh_hant: "這個聊天已經關閉，或是在還沒加入的主機上。",
    }
    LinkedHostNotAdded {
        en: "This Host Hasn’t Been Added",
        zh_hant: "還沒有加入這台主機",
    }
    LinkedHostNotAddedNext {
        en: "To open this link, add that host first.",
        zh_hant: "要打開這個連結，請先新增那台主機。",
    }
    PairingLinkExpired {
        en: "This Pairing Link Has Expired",
        zh_hant: "這個配對連結過期了",
    }
    PairingLinkExpiredNext {
        en: "Run purrdr pair --computer on the host to get a new link.",
        zh_hant: "請在主機上執行 purrdr pair --computer，取得新的連結。",
    }
    AskToUseNewLink {
        en: "Use the New Link?",
        zh_hant: "要改用新的連結嗎？",
    }
    AskToUseNewLinkNext {
        en: "You’re adding another host. Using the new link replaces what you’ve entered.",
        zh_hant: "你正在新增另一台主機。改用新的連結會取代已經填的內容。",
    }
    UseNewLink {
        en: "Use New Link",
        zh_hant: "改用新的連結",
    }
    KeepCurrentLink {
        en: "Keep Current",
        zh_hant: "繼續目前的",
    }
    KeepHostScreenOpen {
        en: "Keep that screen open on the host.",
        zh_hant: "主機上的那個畫面先不要關。",
    }
    NotALink {
        en: "This isn’t a complete pairing link. On the host, copy the whole line that starts with purrdr, then paste it again.",
        zh_hant: "這不是完整的配對連結。請在主機拷貝開頭是 purrdr 的整行，再貼一次。",
    }
    SeveralLinks {
        en: "There is more than one pairing link here. Clear the field and paste only the newest one.",
        zh_hant: "這裡有不只一個配對連結。請清除欄位，只貼上最新的那一個。",
    }
    OlderHost {
        en: "If that shows an error, Purrdr on the host is an older version. Run purrdr update there, then try again.",
        zh_hant: "如果出現錯誤，表示主機上的 Purrdr 是舊版。請先在主機執行 purrdr update，再試一次。",
    }
    OtherWays {
        en: "Other ways to add a host:",
        zh_hant: "其他加入方式：",
    }
    EnterAddress {
        en: "Enter Address and Code",
        zh_hant: "輸入位址與配對碼",
    }
    WhereToFindAddress {
        en: "After you run purrdr pair --computer on the host, it shows both of these below the link.",
        zh_hant: "在主機執行 purrdr pair --computer 後，連結下面會顯示這兩項。",
    }
    HostAddress {
        en: "Address",
        zh_hant: "位址",
    }
    WholeAddress {
        en: "Type all of it, including the number at the end, such as :47821.",
        zh_hant: "請照主機顯示的完整輸入，包括結尾的數字，例如 :47821。",
    }
    PairingCode {
        en: "Pairing Code",
        zh_hant: "配對碼",
    }
    NotAnAddress {
        en: "This isn’t an address Purrdr can use. Type the whole address the host shows next to Address.",
        zh_hant: "這不是能用的位址。請完整輸入主機在 Address 後面顯示的位址。",
    }
    IsThisYourHost {
        en: "Is This Your Host?",
        zh_hant: "這是你的主機嗎？",
    }
    CannotTellByItself {
        en: "This computer can’t tell on its own whether {name} is your host, so please compare. Your pairing code hasn’t been sent yet.",
        zh_hant: "這台電腦沒辦法自己判斷 {name} 是不是你的主機，請你比對一下。配對碼還沒有送出。",
    }
    RunInAnotherTerminal {
        en: "On the host, open another terminal window and run:",
        zh_hant: "在主機另外打開一個終端機視窗，執行：",
    }
    CompareFingerprint {
        en: "Check that TLS fingerprint there matches this exactly, including upper and lower case. The spaces are only here to make it easier to read.",
        zh_hant: "確認那裡的 TLS fingerprint 和下面完全相同，大小寫也要一樣。空格只是為了方便看。",
    }
    IfItDiffers {
        en: "If it is different, choose Cancel. Something other than your host is answering at that address.",
        zh_hant: "如果不同，請按「取消」。在那個位址回應的不是你的主機。",
    }
    TlsFingerprint {
        en: "TLS fingerprint",
        zh_hant: "TLS 指紋",
    }
    FingerprintMatches {
        en: "It Matches, Continue",
        zh_hant: "相同，繼續",
    }
    EnterAgain {
        en: "Enter Again",
        zh_hant: "重新輸入",
    }
    ConnectingToHost {
        en: "Connecting to the Host…",
        zh_hant: "正在連上主機…",
    }
    AddingThisComputer {
        en: "Adding This Computer…",
        zh_hant: "正在加入這台電腦…",
    }
    CannotConnectDirectly {
        en: "Can’t Connect Directly",
        zh_hant: "沒辦法直接連到主機",
    }
    DirectUnreachable {
        en: "This computer can’t reach the host’s address. The two may be on different networks.",
        zh_hant: "這台電腦連不到主機的位址，可能是兩邊不在同一個網路。",
    }
    DirectNotConfirmed {
        en: "Something answered at the host’s address, but this computer can’t confirm it is the host. Nothing was sent.",
        zh_hant: "主機的位址有回應，但沒辦法確認那就是你的主機。沒有送出任何資料。",
    }
    DirectNotRunning {
        en: "The host’s address answered, but the host service isn’t running.",
        zh_hant: "主機的位址有回應，但主機服務沒有在執行。",
    }
    AskToUseRelay {
        en: "You can connect through your relay service instead. What you send stays encrypted between this computer and the host. It counts toward your relay allowance.",
        zh_hant: "可以改成經中繼服務連線。內容全程加密，只有這台電腦和主機看得到。會用到你的中繼額度。",
    }
    UseRelay {
        en: "Use Relay Service",
        zh_hant: "經中繼服務連線",
    }
    EnterCodeOnHost {
        en: "Enter These 6 Digits on the Host",
        zh_hant: "在主機輸入這 6 位數",
    }
    VerificationCode {
        en: "Verification code",
        zh_hant: "驗證碼",
    }
    WhereToEnterCode {
        en: "Go back to the terminal on the host and enter the digits above. You can also approve this computer from a device that already uses this host.",
        zh_hant: "回到主機的終端機畫面，輸入上面的數字。也可以在已經加入這台主機的裝置上核准。",
    }
    SavingHost {
        en: "Saving the Host…",
        zh_hant: "正在儲存主機…",
    }
    HostAdded {
        en: "Host Added",
        zh_hant: "已加入主機",
    }
    HostName {
        en: "Host Name",
        zh_hant: "主機名稱",
    }
    ShowChats {
        en: "Show Chats",
        zh_hant: "看聊天",
    }
    PasteNewLink {
        en: "Paste a New Link",
        zh_hant: "貼上新的連結",
    }
    LinkNotAccepted {
        en: "This Link No Longer Works",
        zh_hant: "這個連結已經不能用了",
    }
    LinkNotAcceptedNext {
        en: "A link works only once and expires after a few minutes. Run this on the host again to get a new one.",
        zh_hant: "連結只能用一次，幾分鐘後就失效。請在主機再執行一次。",
    }
    CodeNotAccepted {
        en: "This Pairing Code Didn’t Work",
        zh_hant: "這個配對碼不能用",
    }
    CodeNotAcceptedNext {
        en: "A code works only once and expires after a few minutes. Check what you typed, or run this on the host again to get a new one.",
        zh_hant: "配對碼只能用一次，幾分鐘後就失效。請檢查有沒有打錯，或在主機再執行一次，取得新的配對碼。",
    }
    AddressUnreachableNext {
        en: "Check the address, including the number at the end, such as :47821. Also make sure the host is on and awake, and that this computer is on a network that can reach it.",
        zh_hant: "請檢查位址，包括結尾的數字，例如 :47821。也請確認主機已開機、沒有睡眠，而且這台電腦所在的網路連得到它。",
    }
    PairingDenied {
        en: "The Host Said No",
        zh_hant: "主機沒有同意",
    }
    PairingDeniedNext {
        en: "Someone declined this computer on the host or another device. If that was a mistake, run this on the host again.",
        zh_hant: "有人在主機或另一台裝置上拒絕了這台電腦。如果是按錯了，請在主機再執行一次。",
    }
    NoApprover {
        en: "No One Can Approve This Computer",
        zh_hant: "現在沒有人能核准這台電腦",
    }
    NoApproverNext {
        en: "Run this on the host and keep that screen open. You will enter the 6 digits there.",
        zh_hant: "請在主機執行這個指令，而且不要關掉那個畫面。等一下要在那裡輸入 6 位數。",
    }
    DifferentHost {
        en: "This Is a Different Host",
        zh_hant: "連到的不是同一台主機",
    }
    DifferentHostNext {
        en: "Nothing was sent to it. Run this on the host you want to add, then try again.",
        zh_hant: "沒有送出任何資料。請在你要加入的主機執行，再試一次。",
    }
    StoppedHalfwayNext {
        en: "Partway through, the host’s identity changed, so Purrdr can’t tell if it’s still the same host. It stopped and didn’t add the host. Check your network, then run this on the host again. If the host lists this computer as a device, remove it there.",
        zh_hant: "加入到一半，主機的身分變了，沒辦法確認還是同一台，所以 Purrdr 停下來了，沒有加入主機。請檢查網路，然後在主機再執行一次。如果主機的裝置清單多出這台電腦，請在主機移除它。",
    }
    HostTooOld {
        en: "Purrdr on the Host Needs an Update",
        zh_hant: "主機上的 Purrdr 需要更新",
    }
    HostTooOldNext {
        en: "Run this on the host. When it finishes, run purrdr pair --computer there and try again.",
        zh_hant: "請在主機執行這個指令。更新完成後，在主機執行 purrdr pair --computer，再試一次。",
    }
    HostOffline {
        en: "The Host Is Offline",
        zh_hant: "主機離線",
    }
    HostOfflineNext {
        en: "Make sure the host is on, awake, and online. Then run this on the host again.",
        zh_hant: "請確認主機已開機、沒有睡眠，而且連得上網路，然後在主機再執行一次。",
    }
    HostUnreachable {
        en: "Can’t Reach the Host",
        zh_hant: "連不到主機",
    }
    HostUnreachableNext {
        en: "Make sure the host is on and awake, and that this computer is on a network that can reach it. Then run this on the host again.",
        zh_hant: "請確認主機已開機、沒有睡眠，而且這台電腦所在的網路連得到它，然後在主機再執行一次。",
    }
    HostNotTrusted {
        en: "Can’t Confirm This Is Your Host",
        zh_hant: "沒辦法確認這是你的主機",
    }
    HostNotTrustedNext {
        en: "The host’s address answered with a certificate this computer doesn’t trust, so nothing was sent. Networks that ask you to sign in can cause this. Check your network, then run this on the host again.",
        zh_hant: "主機的位址出示了這台電腦不信任的憑證，所以沒有送出任何資料。需要登入的網路（例如旅館 Wi-Fi）可能會這樣。請檢查網路，然後在主機再執行一次。",
    }
    HostNotRunning {
        en: "The Host Service Isn’t Running",
        zh_hant: "主機服務沒有在執行",
    }
    HostNotRunningNext {
        en: "To start it, open a terminal on the host and run this. Then run purrdr pair --computer there and try again.",
        zh_hant: "要啟動它，請在主機打開終端機，執行這個指令，然後再執行 purrdr pair --computer，再試一次。",
    }
    AddressNotListed {
        en: "The Host Doesn’t List This Address",
        zh_hant: "主機的位址清單沒有這個位址",
    }
    AddressNotListedNext {
        en: "This address reaches the host, but it isn’t one the host gives out. Run this on the host to see which addresses you can use, then run purrdr pair --computer there and try again.",
        zh_hant: "這個位址連得到主機，但不在主機公布的位址裡。請在主機執行這個指令，看看可以用哪些位址，然後再執行 purrdr pair --computer，再試一次。",
    }
    RelayUnreachable {
        en: "Can’t Reach the Relay Service",
        zh_hant: "連不上中繼服務",
    }
    RelayUnreachableNext {
        en: "This network may be blocking it. Try another network, such as your phone’s hotspot. Then run this on the host again.",
        zh_hant: "可能是目前的網路擋住了。請換一個網路，例如手機的個人熱點，然後在主機再執行一次。",
    }
    RelayBusy {
        en: "The Relay Service Is Busy",
        zh_hant: "中繼服務忙碌中",
    }
    RelayBusyNext {
        en: "Wait a few minutes, then run this on the host again.",
        zh_hant: "請等幾分鐘，然後在主機再執行一次。",
    }
    TooManyDevices {
        en: "Too Many Devices Are Connected",
        zh_hant: "連著這台主機的裝置太多了",
    }
    TooManyDevicesNext {
        en: "Close Purrdr on another device and wait a moment. Then run this on the host again.",
        zh_hant: "請先在另一台裝置關掉 Purrdr，等一下，然後在主機再執行一次。",
    }
    HostBusy {
        en: "The Host Is Busy",
        zh_hant: "主機忙碌中",
    }
    HostBusyNext {
        en: "Wait a minute, then run this on the host again.",
        zh_hant: "請等一分鐘，然後在主機再執行一次。",
    }
    NoSecureStorage {
        en: "This Computer Can’t Store the Sign-In Safely",
        zh_hant: "這台電腦沒辦法安全保存登入資料",
    }
    NoSecureStorageNext {
        en: "Purrdr keeps it only in your system’s password storage, which isn’t responding. Unlock or turn on that storage, then try again. The host was not contacted.",
        zh_hant: "Purrdr 只把登入資料放在系統的密碼儲存區，但它現在沒有回應。請先解鎖或開啟它，再試一次。還沒有聯絡主機。",
    }
    UseSsh {
        en: "Use SSH",
        zh_hant: "使用 SSH",
    }
    AddWithSsh {
        en: "Add a Host with SSH",
        zh_hant: "以 SSH 加入主機",
    }
    SshDestination {
        en: "What you type after ssh in a terminal",
        zh_hant: "在終端機的 ssh 後面打的內容",
    }
    WhatSshDestinationIs {
        en: "For example, a name from your SSH settings, or user@host -p 2222.",
        zh_hant: "例如 SSH 設定裡的名稱，或 user@host -p 2222。",
    }
    NewToSsh {
        en: "This computer hasn’t connected to {name} with SSH before, so please compare. Purrdr hasn’t signed in yet.",
        zh_hant: "這台電腦還沒有以 SSH 連過 {name}，請你比對一下。Purrdr 還沒有登入。",
    }
    RunOnHostItself {
        en: "On the host itself, not over SSH, open a terminal. On a Mac or Linux, run:",
        zh_hant: "直接在主機上（不要經由 SSH）打開終端機。Mac 或 Linux 執行：",
    }
    OnWindowsHost {
        en: "On Windows, run this in PowerShell instead:",
        zh_hant: "Windows 改在 PowerShell 執行：",
    }
    LookUpHostKey {
        en: "Find the host’s SSH fingerprint in a way you trust.",
        zh_hant: "用你信任的方式，找出主機的 SSH 指紋。",
    }
    WhoKnowsHostKey {
        en: "If someone else runs the host, ask them for its SSH fingerprint.",
        zh_hant: "主機由別人管理時，請向他們要主機的 SSH 指紋。",
    }
    CompareHostKey {
        en: "Check that the text starting with SHA256 there matches this exactly, including upper and lower case. The spaces are only here to make it easier to read.",
        zh_hant: "確認那裡 SHA256 開頭的文字和下面完全相同，大小寫也要一樣。空格只是為了方便看。",
    }
    SshFingerprint {
        en: "SSH fingerprint ({name})",
        zh_hant: "SSH 指紋（{name}）",
    }
    IfHostKeyDiffers {
        en: "If it is different, choose Cancel. The computer that answered may not be your host.",
        zh_hant: "如果不同，請按「取消」。回應的可能不是你的主機。",
    }
    HowSshSignsIn {
        en: "Purrdr signs in with this computer’s ssh, using your own settings and keys. It never asks for a password. The host needs the host service.",
        zh_hant: "Purrdr 用這台電腦的 ssh 登入，沿用你原本的設定與金鑰，不會要你輸入密碼。主機要先裝好主機服務。",
    }
    NotAnSshDestination {
        en: "Purrdr can’t use this. Enter only a name or user@host. You can add -p and a port number. Put any other options in your SSH settings.",
        zh_hant: "這個內容不能用。只能輸入名稱或 user@host，後面可以加 -p 和埠號。其他選項請寫在你的 SSH 設定裡。",
    }
    NoSsh {
        en: "This Computer Doesn’t Have SSH",
        zh_hant: "這台電腦沒有 SSH",
    }
    NoSshNext {
        en: "Purrdr couldn’t find the ssh program. On Windows, add OpenSSH Client in Settings, under Optional features. On Linux, install your system’s OpenSSH client. Then quit Purrdr, open it again, and add the host.",
        zh_hant: "找不到 ssh 這個程式。Windows 請到「設定」的「選用功能」加入「OpenSSH 用戶端」；Linux 請安裝系統的 OpenSSH 用戶端。裝好後結束 Purrdr 再重新打開，然後加入主機。",
    }
    SshUnreachable {
        en: "Can’t Reach the Host with SSH",
        zh_hant: "以 SSH 連不到主機",
    }
    SshUnreachableNext {
        en: "The reason isn’t known. Check what you entered, and that the host is on, awake, and has SSH turned on. If you go through another computer to get there, check that one too. If ssh connects in a terminal on this computer, try again here.",
        zh_hant: "沒辦法確定原因。請檢查輸入的內容，並確認主機已開機、沒有睡眠，而且開啟了 SSH。如果中間要經過另一台電腦，也請檢查那一台。在這台電腦的終端機用 ssh 連得上之後，再試一次。",
    }
    SshNeedsPassword {
        en: "SSH Couldn’t Sign In Without a Password",
        zh_hant: "SSH 沒有密碼就登入不了",
    }
    SshNeedsPasswordNext {
        en: "Purrdr doesn’t use passwords, so it can’t sign in here. Set up an SSH key for this host. If your key is locked with a passphrase, unlock it with ssh-add first. When ssh signs in from a terminal without asking anything, try again.",
        zh_hant: "Purrdr 不使用密碼，所以沒辦法登入。請為這台主機設定 SSH 金鑰；如果金鑰有密語，請先用 ssh-add 解鎖。在終端機用 ssh 登入時不會再問任何問題之後，再試一次。",
    }
    SshKeyRefused {
        en: "SSH Couldn’t Sign In with Your Keys",
        zh_hant: "SSH 用你的金鑰登入不了",
    }
    SshKeyRefusedNext {
        en: "Check the user name, and that this computer’s public key was added to the host. If your key is locked with a passphrase, unlock it with ssh-add first. When ssh signs in from a terminal without asking anything, try again.",
        zh_hant: "請檢查使用者名稱，並確認這台電腦的公鑰已經加到主機上。如果金鑰有密語，請先用 ssh-add 解鎖。在終端機用 ssh 登入時不會再問任何問題之後，再試一次。",
    }
    SshHostKeyChanged {
        en: "The Host’s Fingerprint Has Changed",
        zh_hant: "主機的指紋和之前不同",
    }
    SshHostKeyChangedNext {
        en: "Purrdr stopped before signing in. The host may have been reinstalled, or another computer may be answering in its place. First find out why it changed. If the change is expected, connect with ssh in a terminal on this computer and fix the record it warns about. When ssh signs in without a warning, add the host again.",
        zh_hant: "Purrdr 在登入之前就停下來了。可能是主機重裝過，也可能是別台電腦冒充它。請先查清楚為什麼不同。確定沒有問題後，在這台電腦的終端機用 ssh 連線，照警告處理好舊的紀錄。ssh 登入時不再出現警告之後，再加入一次。",
    }
    SshRecordMissing {
        en: "The Host’s Fingerprint Isn’t on Record",
        zh_hant: "沒有這台主機的指紋紀錄",
    }
    SshRecordMissingNext {
        en: "Purrdr stopped before signing in. Try again to check the fingerprint.",
        zh_hant: "Purrdr 在登入之前就停下來了。請再試一次，比對指紋。",
    }
    NoHostService {
        en: "The Host Service Isn’t Installed There",
        zh_hant: "那台電腦沒有安裝主機服務",
    }
    NoHostServiceNext {
        en: "SSH signed in, but the user you signed in as doesn’t have the host service. Install it on that computer as the same user, then try again. The steps are at github.com/raychiutw/purrdr.host.",
        zh_hant: "SSH 登入成功，但登入的那個使用者沒有安裝主機服務。請在那台電腦以同一個使用者安裝，再試一次。安裝步驟在 github.com/raychiutw/purrdr.host。",
    }
    StartOverSshNext {
        en: "To start it, open a terminal on the host as the user you signed in as and run this. Then try again.",
        zh_hant: "要啟動它，請在主機以登入的那個使用者打開終端機，執行這個指令，再試一次。",
    }
    UpdateOverSshNext {
        en: "Run this on the host as the user you signed in as. When it finishes, try again.",
        zh_hant: "請在主機以登入的那個使用者執行這個指令。更新完成後再試一次。",
    }
    FailedOverSshNext {
        en: "The reason isn’t known. Check that ssh signs in from a terminal on this computer without asking anything, then try again.",
        zh_hant: "原因不明。請確認在這台電腦的終端機用 ssh 登入時不會問任何問題，再試一次。",
    }
    HostNotSaved {
        en: "The Host Couldn’t Be Saved",
        zh_hant: "主機沒有存起來",
    }
    HostNotSavedNext {
        en: "Nothing was kept on this computer. Make sure your system’s password storage is unlocked and the disk isn’t full. Then run this on the host again.",
        zh_hant: "這台電腦沒有留下任何資料。請確認系統的密碼儲存區已解鎖、磁碟還有空間，然後在主機再執行一次。",
    }
    PairingFailed {
        en: "The Host Couldn’t Be Added",
        zh_hant: "沒有加入主機",
    }
    PairingFailedNext {
        en: "The connection ended and the reason isn’t known. Make sure the host is online, then run this on the host again.",
        zh_hant: "連線中斷了，原因不明。請確認主機連得上網路，然後在主機再執行一次。",
    }
    UpdateHereNext {
        en: "Open a terminal on this computer and run this. When it finishes, try again.",
        zh_hant: "請在這台電腦打開終端機，執行這個指令。更新完成後再試一次。",
    }
    BusyHereNext {
        en: "Wait a minute, then try again.",
        zh_hant: "請等一分鐘再試一次。",
    }
    NotSavedHereNext {
        en: "Make sure your system’s password storage is unlocked and the disk isn’t full. Then try again.",
        zh_hant: "請確認系統的密碼儲存區已解鎖、磁碟還有空間，再試一次。",
    }
    FailedHereNext {
        en: "The host service on this computer didn’t answer as expected. To see how it is doing, open a terminal and run this. Then try again.",
        zh_hant: "這台電腦的主機服務沒有正常回應。請打開終端機，執行這個指令看看它的狀況，再試一次。",
    }
    ThisComputerMayRemain {
        en: "The host may still list this computer.",
        zh_hant: "主機的裝置清單可能還留著這台電腦。",
    }
    HostMayRemember {
        en: "{name} may still list this computer. To check, run this on the host. If you see this computer, run purrdr revoke followed by its ID.",
        zh_hant: "{name} 的裝置清單可能還留著這台電腦。要確認的話，請在主機執行這個指令；看到這台電腦時，再執行 purrdr revoke 加上它的 ID。",
    }
    SomeHostMayRemember {
        en: "The host you stopped adding may still list this computer. To check, run this on the host. If you see this computer, run purrdr revoke followed by its ID.",
        zh_hant: "剛才取消加入的主機，裝置清單可能還留著這台電腦。要確認的話，請在主機執行這個指令；看到這台電腦時，再執行 purrdr revoke 加上它的 ID。",
    }
    HostKeysStay {
        en: "This computer may still have the SSH host key record for {name}. To delete it, open ssh_known_hosts in Purrdr’s settings folder and remove the matching line.",
        zh_hant: "這台電腦可能還留著 {name} 的 SSH 主機金鑰紀錄。要刪除的話，請打開 Purrdr 設定資料夾裡的 ssh_known_hosts，刪掉對應的那一行。",
    }
    SettingsDamaged {
        en: "Some of your settings couldn’t be read, so Purrdr is using its defaults for them. The original file was kept in the settings folder as {name}. If a host is missing, add it again.",
        zh_hant: "有些設定讀不出來，先改用預設值。原本的檔案已經留在設定資料夾，檔名是 {name}。如果少了主機，請重新加入。",
    }
    SettingsUnreadable {
        en: "Your settings couldn’t be read. To keep them safe, changes you make now won’t be saved. Quit Purrdr and open it again.",
        zh_hant: "讀不到你的設定。為了不弄丟原本的內容，這次的更改不會存起來。請結束 Purrdr 再重新打開。",
    }
    AlreadyOpen {
        en: "Purrdr is already open. Look for its window. If you can’t find it, quit Purrdr and open it again.",
        zh_hant: "Purrdr 已經開著。請找一下它的視窗；找不到的話，先結束 Purrdr 再重新打開。",
    }
    CannotStart {
        en: "Purrdr couldn’t open. Close some other apps and try again. If that doesn’t help, restart your computer.",
        zh_hant: "Purrdr 打不開。請關掉一些其他程式再試一次；還是不行的話，請重新啟動電腦。",
    }
    CannotOpenWindow {
        en: "Purrdr couldn’t open its window. Restart your computer and try again.",
        zh_hant: "Purrdr 開不了視窗。請重新啟動電腦，再試一次。",
    }
    GotIt {
        en: "Got It",
        zh_hant: "知道了",
    }
    You {
        en: "You",
        zh_hant: "你",
    }
    Code {
        en: "Code",
        zh_hant: "程式碼",
    }
    Table {
        en: "Table",
        zh_hant: "表格",
    }
    CopyCode {
        en: "Copy code",
        zh_hant: "拷貝程式碼",
    }
    CopyMessage {
        en: "Copy message",
        zh_hant: "拷貝訊息",
    }
    LatestMessage {
        en: "Go to the latest message",
        zh_hant: "回到最新的訊息",
    }
    LoadingEarlier {
        en: "Loading earlier messages…",
        zh_hant: "正在載入較早的訊息…",
    }
    LoadingConversation {
        en: "Loading messages…",
        zh_hant: "正在載入訊息…",
    }
    NothingSaidYet {
        en: "Nothing here yet. Messages show up once the agent starts.",
        zh_hant: "這裡還沒有內容。Agent 開始後，訊息會顯示在這裡。",
    }
    ConversationUnreadable {
        en: "Can’t read this chat right now. Trying again…",
        zh_hant: "暫時讀不到這個聊天，正在再試一次…",
    }
    ConversationBehind {
        en: "Can’t get new messages right now. Trying again…",
        zh_hant: "暫時收不到新訊息，正在再試一次…",
    }
    UpdateToRead {
        en: "Update Purrdr on this host to read chats",
        zh_hant: "更新這台主機上的 Purrdr，才能看對話",
    }
    HowToUpdate {
        en: "Run this on the host. Messages show up when it finishes.",
        zh_hant: "請在主機執行這個指令。更新完成後，訊息會顯示在這裡。",
    }
    OneStep {
        en: "1 step",
        zh_hant: "1 個步驟",
    }
    StepCount {
        en: "{count} steps",
        zh_hant: "{count} 個步驟",
    }
    Result {
        en: "Result",
        zh_hant: "結果",
    }
    StepFailed {
        en: "Failed",
        zh_hant: "失敗",
    }
    OnlyPartShown {
        en: "Only part of the result is shown",
        zh_hant: "只顯示部分結果",
    }
    NotAvailableOffline {
        en: "Not available offline",
        zh_hant: "離線時看不到，連上後再載入",
    }
    DetailsLeftOut {
        en: "Details aren’t available offline. They load when you reconnect.",
        zh_hant: "詳細內容離線時看不到，連上後再載入。",
    }
    LostConnection {
        en: "Connection lost. Reconnecting…",
        zh_hant: "連線中斷，正在重新連線",
    }
    Terminal {
        en: "Terminal",
        zh_hant: "終端機",
    }
    Conversation {
        en: "Conversation",
        zh_hant: "對話",
    }
    ShowTerminal {
        en: "Show Terminal",
        zh_hant: "顯示終端機",
    }
    ShowConversation {
        en: "Show Conversation",
        zh_hant: "顯示對話",
    }
    TerminalScreen {
        en: "Terminal screen",
        zh_hant: "終端機畫面",
    }
    Paste {
        en: "Paste",
        zh_hant: "貼上",
    }
    BackToLatest {
        en: "Back to Latest",
        zh_hant: "回到最新",
    }
    ConnectingToTerminal {
        en: "Connecting to the terminal…",
        zh_hant: "正在連到終端機…",
    }
    TerminalReconnecting {
        en: "The connection was lost. Reconnecting… What you type now isn’t sent.",
        zh_hant: "連線中斷，正在重新連線…現在打的字不會送出。",
    }
    TerminalReadOnly {
        en: "This computer can only watch.",
        zh_hant: "這台電腦只能看，不能操作。",
    }
    TerminalInUse {
        en: "Another device is using this terminal.",
        zh_hant: "別的裝置正在使用這個終端機。",
    }
    UseItHere {
        en: "Use It Here",
        zh_hant: "改由這裡操作",
    }
    ConnectAgain {
        en: "Connect Again",
        zh_hant: "重新連線",
    }
    TerminalLetGo {
        en: "This terminal was disconnected on the host.",
        zh_hant: "主機已經中斷這個終端機的連線。",
    }
    TerminalNotFound {
        en: "This terminal is no longer on the host.",
        zh_hant: "主機上已經沒有這個終端機。",
    }
    TerminalExited {
        en: "The program in this terminal has ended.",
        zh_hant: "終端機裡的程式已經結束。",
    }
    TerminalInterrupted {
        en: "The connection was lost. The last things you typed may not have arrived, and won’t be sent again.",
        zh_hant: "連線中斷了。最後打的字可能沒有送到，也不會再送一次。",
    }
    TerminalEnded {
        en: "The terminal ended for an unknown reason.",
        zh_hant: "終端機結束了，原因不明。",
    }
    PastedTooMuch {
        en: "That’s too much to paste at once, so nothing was sent. Paste it in smaller parts.",
        zh_hant: "貼上的內容太長，沒有送出。請分成幾次貼上。",
    }
    SearchChats {
        en: "Search Chats",
        zh_hant: "搜尋聊天",
    }
    SortAndFilter {
        en: "Sort and Filter",
        zh_hant: "排序與篩選",
    }
    ShowHeading {
        en: "Show",
        zh_hant: "顯示",
    }
    AllHosts {
        en: "All Hosts",
        zh_hant: "所有主機",
    }
    OnlyChatsOn {
        en: "Showing chats on {name}",
        zh_hant: "只顯示 {name} 的聊天",
    }
    ShowHost {
        en: "Show Host",
        zh_hant: "顯示主機",
    }
    SortBy {
        en: "Sort By",
        zh_hant: "排序方式",
    }
    SortHeading {
        en: "Sort",
        zh_hant: "排序",
    }
    NeedsYouFirst {
        en: "Needs You First",
        zh_hant: "需要你優先",
    }
    RecentActivity {
        en: "Recent Activity",
        zh_hant: "最近活動",
    }
    Name {
        en: "Name",
        zh_hant: "名稱",
    }
    NoResults {
        en: "No results",
        zh_hant: "沒有結果",
    }
    OneResult {
        en: "1 result",
        zh_hant: "1 個結果",
    }
    Results {
        en: "{count} results",
        zh_hant: "{count} 個結果",
    }
    NeedsYou {
        en: "Needs You",
        zh_hant: "需要你",
    }
    ChatsNeedYou {
        en: "{count} Chats Need You",
        zh_hant: "{count} 個聊天需要你",
    }
    NamedAgentNeedsYou {
        en: "{name} needs you.",
        zh_hant: "{name} 需要你。",
    }
    NamedAgentNeedsYouSaying {
        en: "{name} needs you: {message}",
        zh_hant: "{name} 需要你：{message}",
    }
    NamedAgentStillWaits {
        en: "{name} is still waiting for you.",
        zh_hant: "{name} 仍在等你。",
    }
    SomeAgentStillWaits {
        en: "An agent is still waiting for you.",
        zh_hant: "Agent 仍在等你。",
    }
    SomeAgentNeedsYou {
        en: "An agent needs you.",
        zh_hant: "Agent 需要你。",
    }
    SomeAgentNeedsYouSaying {
        en: "An agent needs you: {message}",
        zh_hant: "Agent 需要你：{message}",
    }
    NamedAgentIsDone {
        en: "{name} is done.",
        zh_hant: "{name} 完成了。",
    }
    NamedAgentIsDoneSaying {
        en: "{name} is done: {message}",
        zh_hant: "{name} 完成了：{message}",
    }
    SomeAgentIsDone {
        en: "An agent is done.",
        zh_hant: "Agent 完成了。",
    }
    SomeAgentIsDoneSaying {
        en: "An agent is done: {message}",
        zh_hant: "Agent 完成了：{message}",
    }
    NamedHostIsOffline {
        en: "{name} Is Offline",
        zh_hant: "{name} 離線",
    }
    OutOfReachForLong {
        en: "It hasn’t been reachable for 15 minutes.",
        zh_hant: "已經 15 分鐘連不上。",
    }
    NamedHostIsBack {
        en: "{name} Is Back Online",
        zh_hant: "{name} 已恢復連線",
    }
    ChatsAreBack {
        en: "You can read and reply to chats again.",
        zh_hant: "可以繼續看聊天、回覆。",
    }
    Working {
        en: "Working",
        zh_hant: "工作中",
    }
    Done {
        en: "Done",
        zh_hant: "完成",
    }
    Idle {
        en: "Idle",
        zh_hant: "閒置",
    }
    LoadingChats {
        en: "Loading your chats…",
        zh_hant: "正在讀取聊天…",
    }
    NoChatsYet {
        en: "No chats yet",
        zh_hant: "還沒有聊天",
    }
    ChooseAChat {
        en: "Choose a chat on the left",
        zh_hant: "從左側選一個聊天",
    }
    ChatMenu {
        en: "Chat",
        zh_hant: "聊天",
    }
    NextChat {
        en: "Next Chat",
        zh_hant: "下一個聊天",
    }
    PreviousChat {
        en: "Previous Chat",
        zh_hant: "上一個聊天",
    }
    NextNeedingYou {
        en: "Next Chat That Needs You",
        zh_hant: "下一個需要你的聊天",
    }
    PinChat {
        en: "Pin Chat",
        zh_hant: "釘選聊天",
    }
    UnpinChat {
        en: "Unpin Chat",
        zh_hant: "取消釘選聊天",
    }
    Pin {
        en: "Pin",
        zh_hant: "釘選",
    }
    Unpin {
        en: "Unpin",
        zh_hant: "取消釘選",
    }
    MuteChat {
        en: "Mute Chat",
        zh_hant: "靜音聊天",
    }
    UnmuteChat {
        en: "Unmute Chat",
        zh_hant: "取消靜音聊天",
    }
    Mute {
        en: "Mute",
        zh_hant: "靜音",
    }
    Unmute {
        en: "Unmute",
        zh_hant: "取消靜音",
    }
    MarkUnread {
        en: "Mark as Unread",
        zh_hant: "標成未讀",
    }
    Unread {
        en: "Unread",
        zh_hant: "未讀",
    }
    WhileYouWereAway {
        en: "While you were away · {turns} · worked {minutes} min",
        zh_hant: "你離開期間 · {turns} · 工作 {minutes} 分鐘",
    }
    ReadingWhileAway {
        en: "While you were away · Loading…",
        zh_hant: "你離開期間 · 正在讀取…",
    }
    OneTurn {
        en: "1 turn",
        zh_hant: "1 輪",
    }
    Turns {
        en: "{count} turns",
        zh_hant: "{count} 輪",
    }
    WhileAway {
        en: "While away",
        zh_hant: "離開期間",
    }
    RepliedWhileAway {
        en: "New replies while you were away",
        zh_hant: "離開期間有新回覆",
    }
    Muted {
        en: "Muted",
        zh_hant: "已靜音",
    }
    TryAgainEllipsis {
        en: "Try Again…",
        zh_hant: "再試一次…",
    }
    TryAgain {
        en: "Try Again",
        zh_hant: "再試一次",
    }
    TryHostAgain {
        en: "Try {name} again",
        zh_hant: "再試一次連上 {name}",
    }
    HostAlreadyHere {
        en: "This Host Is Already Here",
        zh_hant: "這台主機已經加入過了",
    }
    AskToAddMethod {
        en: "This is the same host as {name}. Add {method} as another way to connect to it? Its name, pinned chats, and current connection stay the same.",
        zh_hant: "這和「{name}」是同一台主機。要把「{method}」加成它的另一種連線方式嗎？名稱、釘選的聊天和目前使用的連線方式都不會變。",
    }
    AddAsConnection {
        en: "Add Connection",
        zh_hant: "加為連線方式",
    }
    ConnectionAdded {
        en: "Connection Added",
        zh_hant: "已加為連線方式",
    }
    ConnectionAddedNote {
        en: "{name} now has another way to connect. It still uses the same one as before.",
        zh_hant: "「{name}」多了一種連線方式。目前使用的仍是原本的那一種。",
    }
    Connections {
        en: "Connections",
        zh_hant: "連線方式",
    }
    ConnectionsForHost {
        en: "Connections for {name}",
        zh_hant: "「{name}」的連線方式",
    }
    BackToHosts {
        en: "Back to Hosts",
        zh_hant: "回到主機",
    }
    BackToConnections {
        en: "Back to Connections",
        zh_hant: "回到連線方式",
    }
    MethodInUse {
        en: "In Use",
        zh_hant: "目前使用",
    }
    UseMethod {
        en: "Use",
        zh_hant: "使用",
    }
    UseNamedMethod {
        en: "Use {name}",
        zh_hant: "使用 {name}",
    }
    MoreForMethod {
        en: "More for {name}",
        zh_hant: "{name} 的更多選項",
    }
    MoveUp {
        en: "Move Up",
        zh_hant: "上移",
    }
    MoveDown {
        en: "Move Down",
        zh_hant: "下移",
    }
    HowToOrder {
        en: "Drag to change the order, or select a connection’s ⋯ button and press {key}-Up or {key}-Down. If you remove the one in use, Purrdr goes to the first one left.",
        zh_hant: "拖拉可以調整順序；也可以移到「⋯」按鈕，按 {key} 加上、下鍵。移除目前使用的那一種時，會改用剩下的第一種。",
    }
    MethodUsedForNow {
        en: "Using for Now",
        zh_hant: "暫時使用中",
    }
    MethodChosen {
        en: "Your Choice",
        zh_hant: "你選的",
    }
    ResumeMethod {
        en: "Resume",
        zh_hant: "恢復使用",
    }
    MethodRests {
        en: "Paused for a few minutes. {reason}",
        zh_hant: "先暫停幾分鐘。{reason}",
    }
    MethodPaused {
        en: "Paused. {reason} When it’s fixed, choose Resume from this connection’s ⋯ menu.",
        zh_hant: "已暫停使用。{reason}處理好之後，在這一種的「⋯」選「恢復使用」。",
    }
    MethodLeadsElsewhere {
        en: "A different host answered. If you reinstalled the host, remove this connection, then add it again. Or use another connection.",
        zh_hant: "回應的是另一台主機。如果你重裝過主機，請移除這種連線方式，再新增一次。也可以改用別種。",
    }
    MethodNotSignedIn {
        en: "This computer can no longer sign in this way. Add this connection again, or use another one.",
        zh_hant: "這台電腦已經不能用這種方式登入。請把這種連線方式再新增一次，或改用別種。",
    }
    TryOthers {
        en: "Use another connection when the one in use doesn’t work",
        zh_hant: "連不上時自動改用其他連線方式",
    }
    HowTryingOthersWorks {
        en: "Purrdr tries the others in the order above. It never changes a connection that’s working.",
        zh_hant: "目前使用的那一種連不上時，依上面的順序試其他種。連著的時候不會更換。",
    }
    TryRelayToo {
        en: "The relay service may be used too",
        zh_hant: "也可以自動改用中繼服務",
    }
    RelayHasLimits {
        en: "This counts toward your relay service’s limits, such as messages per day and connected devices.",
        zh_hant: "會用到中繼服務的額度，例如每天的訊息數，以及同時連線的裝置數。",
    }
    UsingInstead {
        en: "{current} didn’t work, so Purrdr is using {name} for now.",
        zh_hant: "「{current}」連不上，暫時改用「{name}」。",
    }
    WhenItGoesBack {
        en: "Your choice hasn’t changed. Purrdr tries it first the next time it has to connect.",
        zh_hant: "你選的連線方式沒有變。下次需要重新連線時，會先試你選的那一種。",
    }
    WhenFixedSwitchBack {
        en: "Your choice hasn’t changed, but it’s paused. When it’s fixed, switch back.",
        zh_hant: "你選的連線方式沒有變，但已經暫停使用。處理好之後，再按「切回」。",
    }
    SwitchBack {
        en: "Switch Back",
        zh_hant: "切回",
    }
    SwitchBackTo {
        en: "Switch back to {name}",
        zh_hant: "切回「{name}」",
    }
    NothingWorks {
        en: "None of the connections work right now. The list of connections says why. Purrdr keeps trying the ones that aren’t paused, waiting longer each time.",
        zh_hant: "現在每一種連線方式都連不上，原因寫在連線方式的清單裡。沒有暫停的會自動再試，間隔會慢慢拉長。",
    }
    ConnectionsNotSaved {
        en: "This change couldn’t be saved, so the connections stay as they were. Make sure the disk isn’t full, then try again.",
        zh_hant: "這次的更改沒有存起來，所以連線方式維持原樣。請確認磁碟還有空間，再試一次。",
    }
    ConnectionNotRemoved {
        en: "Couldn’t remove this connection. Unlock your system’s password storage, then remove it again.",
        zh_hant: "沒有移除這種連線方式。請解鎖系統的密碼儲存區，再移除一次。",
    }
    AddConnection {
        en: "Add Connection…",
        zh_hant: "新增連線方式…",
    }
    AddConnectionTo {
        en: "Add a Connection to {name}",
        zh_hant: "為「{name}」新增連線方式",
    }
    HowAddingWorks {
        en: "Connect to {name} in another way, such as a different address or SSH. A different host will be added as a new one.",
        zh_hant: "用另一種方式連到「{name}」，例如另一個位址或 SSH。如果連到的是別台主機，會當成新的主機加入。",
    }
    AddedAsAnotherHost {
        en: "Purrdr couldn’t tell that this is {name}, so it was added as a new host. {name} hasn’t changed. If you reinstalled {name}, remove the old one and keep this one.",
        zh_hant: "沒辦法確認這就是「{name}」，所以當成新的主機加入。「{name}」沒有變。如果你重裝過「{name}」，請移除舊的那一台，留下這一台。",
    }
    AskToRemoveMethod {
        en: "Remove This Connection?",
        zh_hant: "要移除這種連線方式嗎？",
    }
    RemovingAMethod {
        en: "{host} will no longer be reached through {name}. Its other connections stay.",
        zh_hant: "以後不會再用「{name}」連到「{host}」。其他連線方式都會留著。",
    }
    RemovingTheMethodInUse {
        en: "You’re using {name} now. After you remove it, Purrdr connects to {host} through {next} right away.",
        zh_hant: "目前使用的就是「{name}」。移除後會立刻改用「{next}」連到「{host}」。",
    }
    RemovingTheLastMethod {
        en: "{name} is the only connection left, so removing it removes the host. This computer will no longer be able to connect to it. If the host is offline, it may still list this computer.",
        zh_hant: "「{name}」是最後一種連線方式，移除它就會移除這台主機。這台電腦將不能再連上它。如果主機離線，主機的裝置清單可能還會留著這台電腦。",
    }
    RelayMethod {
        en: "Relay Service",
        zh_hant: "中繼服務",
    }
    SignInUpdated {
        en: "Its sign-in was updated. The name and your pinned chats stay the same.",
        zh_hant: "登入資料已經更新。名稱和釘選的聊天都沒有變。",
    }
    Connecting {
        en: "Connecting…",
        zh_hant: "正在連線…",
    }
    Connected {
        en: "Connected",
        zh_hant: "已連線",
    }
    ConnectedThroughRelay {
        en: "Connected · Through a relay service",
        zh_hant: "已連線 · 經中繼服務",
    }
    ConnectedOverSsh {
        en: "Connected · Over SSH",
        zh_hant: "已連線 · 經 SSH",
    }
    ConnectedOverHttps {
        en: "Connected · Over HTTPS",
        zh_hant: "已連線 · 經 HTTPS",
    }
    ConnectedHere {
        en: "Connected · On this computer",
        zh_hant: "已連線 · 在這台電腦上",
    }
    HostIsOffline {
        en: "Offline",
        zh_hant: "離線",
    }
    HostNotSignedIn {
        en: "Can’t sign in",
        zh_hant: "無法登入",
    }
    HostNeedsUpdate {
        en: "Needs an update",
        zh_hant: "需要更新",
    }
    AnotherHostAnswered {
        en: "A different host answered",
        zh_hant: "回應的是另一台主機",
    }
    NoHerdr {
        en: "herdr isn’t installed",
        zh_hant: "沒有安裝 herdr",
    }
    HerdrNotRunning {
        en: "herdr isn’t running",
        zh_hant: "herdr 沒有執行",
    }
    HerdrNotResponding {
        en: "herdr isn’t responding",
        zh_hant: "herdr 沒有回應",
    }
    LastConnected {
        en: "{status} · Last connected {time}",
        zh_hant: "{status} · 最後連線：{time}",
    }
    ConnectedReadOnly {
        en: "Connected · Read-Only",
        zh_hant: "已連線 · 唯讀",
    }
    ReadOnly {
        en: "Read-Only",
        zh_hant: "唯讀",
    }
    ReadOnlyDevice {
        en: "Read-Only Device",
        zh_hant: "唯讀裝置",
    }
    WhyReadOnly {
        en: "This computer is paired read-only. It can look at this host but can’t change it. To make changes, create a new pairing code on the host without choosing read-only, then pair again.",
        zh_hant: "這台電腦以唯讀方式配對，只能查看，不能改變這台主機。要改，請在主機上產生新的配對碼，不要選唯讀，再重新配對。",
    }
    CannotChangeReadOnly {
        en: "This computer is paired read-only and can’t change this host.",
        zh_hant: "這台電腦配對成唯讀，不能改變這台主機。",
    }
    CannotUpdateReadOnly {
        en: "This computer is paired read-only and can’t update the host service or change automatic updates.",
        zh_hant: "這台電腦配對成唯讀，不能更新主機服務或變更自動更新。",
    }
    CannotClearReadOnly {
        en: "This computer is paired read-only and can’t clear device authorizations.",
        zh_hant: "這台電腦配對成唯讀，不能清除裝置授權。",
    }
    EndedSentence {
        en: "{name}.",
        zh_hant: "{name}。",
    }
    HostIsUnreachable {
        en: "Can’t connect",
        zh_hant: "無法連線",
    }
    CannotConnectToHost {
        en: "Can’t Connect to This Host",
        zh_hant: "連不上這台主機",
    }
    HostService {
        en: "Host Service",
        zh_hant: "主機服務",
    }
    Tools {
        en: "ADE",
        zh_hant: "ADE",
    }
    LastTimeItWas {
        en: "Was {name}",
        zh_hant: "上次是 {name}",
    }
    UpdatingNow {
        en: "Updating…",
        zh_hant: "正在更新…",
    }
    UpdateAvailable {
        en: "Update available",
        zh_hant: "有新版",
    }
    LookNotUpdate {
        en: "You can look, not update",
        zh_hant: "可以查看，不能更新",
    }
    HostNotReachedNow {
        en: "This Host Isn’t Connected",
        zh_hant: "現在沒有連上這台主機",
    }
    WhatIsShownIsOld {
        en: "What’s shown is from the last time it was connected. You can make changes once it’s back.",
        zh_hant: "這裡顯示的是上次連線時的內容。連上後才能更改。",
    }
    UpkeepOffline {
        en: "Couldn’t reach the host. Check the connection, then try again.",
        zh_hant: "沒有連上主機。請確認連線，再試一次。",
    }
    UpkeepNeedsUpdate {
        en: "Update the host service to do this from Purrdr.",
        zh_hant: "更新主機服務後，才能從 Purrdr 做這件事。",
    }
    UpkeepHostBusy {
        en: "The host is busy. Wait a moment, then try again.",
        zh_hant: "主機正在忙。請稍等一下，再試一次。",
    }
    UpkeepUnsure {
        en: "Not sure the change went through.",
        zh_hant: "不確定有沒有改成功。",
    }
    ReadsAgainWhenBack {
        en: "Purrdr reads it again once the host is connected, and doesn’t send it again.",
        zh_hant: "連上主機後會重新讀取，不會再送一次。",
    }
    UpkeepFailed {
        en: "The host couldn’t do it. Try again.",
        zh_hant: "主機沒有做到。請再試一次。",
    }
    CouldNotRead {
        en: "Couldn’t Read This from the Host",
        zh_hant: "沒有從主機讀到這些資料",
    }
    ReadingFromHost {
        en: "Reading from the host…",
        zh_hant: "正在從主機讀取…",
    }
    WaitingForHost {
        en: "Waiting for the host",
        zh_hant: "正在等主機確認",
    }
    UpdateItOnce {
        en: "Update It Once on the Host",
        zh_hant: "要先在主機上更新一次",
    }
    ManagingNeedsVersion {
        en: "To be managed from Purrdr, the host service needs {needed} or later (this host has {now}). Run this on the host:",
        zh_hant: "從 Purrdr 管理主機服務需要 {needed} 以上（這台主機是 {now}）。請在主機上執行：",
    }
    ManagingNeedsUpdate {
        en: "The host service on this host is too old to be managed from Purrdr. Run this on the host:",
        zh_hant: "這台主機的主機服務太舊，還不能從 Purrdr 管理。請在主機上執行：",
    }
    NotTheInstalledCopy {
        en: "This host service isn’t the installed copy, so it can’t be managed from Purrdr.",
        zh_hant: "這台主機跑的不是安裝好的主機服務，無法從 Purrdr 管理。",
    }
    NewestVersion {
        en: "Latest Version",
        zh_hant: "最新版本",
    }
    IsUpToDate {
        en: "Up to date",
        zh_hant: "已是最新版",
    }
    CouldNotCheck {
        en: "Couldn’t check",
        zh_hant: "無法檢查",
    }
    UpdateToEllipsis {
        en: "Update to {name}…",
        zh_hant: "更新到 {name}…",
    }
    AskToUpdateHost {
        en: "Update the Host Service?",
        zh_hant: "要更新主機服務嗎？",
    }
    UpdateNow {
        en: "Update",
        zh_hant: "更新",
    }
    AgentsToInterrupt {
        en: "Agents working now: {count}. Updating restarts the host service and may interrupt them. ",
        zh_hant: "目前有 {count} 個 Agent 正在工作。更新會重新啟動主機服務，可能中斷它們。",
    }
    MayInterruptAgents {
        en: "Agents may be working on this host. Updating restarts the host service and may interrupt them. ",
        zh_hant: "這台主機可能有 Agent 正在工作。更新會重新啟動主機服務，可能中斷它們。",
    }
    NoAgentToInterrupt {
        en: "No agents are working now. Updating restarts the host service. ",
        zh_hant: "目前沒有 Agent 在工作。更新會重新啟動主機服務。",
    }
    WhatUpdatingDoes {
        en: "The connection drops for a moment, then Purrdr reconnects and checks the result.",
        zh_hant: "更新時連線會短暫中斷，之後 Purrdr 會自動重新連線並確認結果。",
    }
    AlreadyUpdating {
        en: "An update of the host service is already in progress.",
        zh_hant: "主機服務已有更新正在進行。",
    }
    ResultShowsHere {
        en: "The result shows here when it finishes.",
        zh_hant: "完成後會顯示結果。",
    }
    UpdatingTo {
        en: "Updating to {name}…",
        zh_hant: "正在更新到 {name}…",
    }
    ReconnectingAfterUpdate {
        en: "Reconnecting…",
        zh_hant: "正在重新連線…",
    }
    NotUpdatedTwice {
        en: "Once connected, the version is checked. The update isn’t sent again.",
        zh_hant: "連上後會確認版本，不會再送一次更新。",
    }
    UpdateSteps {
        en: "Update steps",
        zh_hant: "更新的步驟",
    }
    HostStartsUpdating {
        en: "The host starts updating",
        zh_hant: "主機開始更新",
    }
    HostRestarts {
        en: "The host service restarts and the connection drops",
        zh_hant: "主機服務重新啟動，連線會中斷",
    }
    PurrdrReconnects {
        en: "Reconnect",
        zh_hant: "重新連線",
    }
    PurrdrChecksVersion {
        en: "Check the version",
        zh_hant: "確認版本",
    }
    StepDone {
        en: "Done",
        zh_hant: "完成",
    }
    StepNow {
        en: "In progress",
        zh_hant: "進行中",
    }
    StepLater {
        en: "Not started",
        zh_hant: "還沒開始",
    }
    HostWasUpdated {
        en: "Host service updated to {name}.",
        zh_hant: "主機服務已更新到 {name}。",
    }
    HostIsUpToDate {
        en: "The host service is already up to date.",
        zh_hant: "主機服務已經是最新版。",
    }
    HostWentBack {
        en: "{name} didn’t start, so {old} was put back.",
        zh_hant: "{name} 無法啟動，已換回 {old}。",
    }
    KeepUsingTheOldOne {
        en: "You can keep using it. Wait for the next version, or check the log on the host.",
        zh_hant: "可以繼續使用。等下一個版本，或查看主機上的記錄。",
    }
    HostWasNotUpdated {
        en: "The host service wasn’t updated.",
        zh_hant: "主機服務沒有更新。",
    }
    TheHostSays {
        en: "The host says: {name}",
        zh_hant: "主機回報：{name}",
    }
    MakeSureItIsOnline {
        en: "Make sure the host is online, then try again.",
        zh_hant: "請確認主機有連上網路，再試一次。",
    }
    UpdateDidNotStart {
        en: "The host couldn’t start the update.",
        zh_hant: "主機無法開始更新。",
    }
    CouldNotConfirmUpdate {
        en: "Couldn’t confirm the update to {name}.",
        zh_hant: "無法確認是否已更新到 {name}。",
    }
    CheckingOnlyLooks {
        en: "It may have finished. Check Again reads the host’s version and doesn’t update again.",
        zh_hant: "更新可能已經完成。重新檢查會讀取主機目前的版本，不會再更新一次。",
    }
    UpdateChannel {
        en: "Update Channel",
        zh_hant: "更新頻道",
    }
    WhatBetaIs {
        en: "Beta gets new versions earlier, but they may be less stable.",
        zh_hant: "Beta 會更早拿到新版，但可能比較不穩定。",
    }
    StableChannel {
        en: "Stable",
        zh_hant: "穩定版",
    }
    AutomaticUpdates {
        en: "Automatic Updates",
        zh_hant: "自動更新",
    }
    HowHostUpdatesItself {
        en: "The host updates itself when a new version is out.",
        zh_hant: "有新版時，主機會自己更新。",
    }
    LastUpdateCheck {
        en: "Last Update",
        zh_hant: "上次更新",
    }
    ChannelNotChanged {
        en: "The update channel wasn’t changed.",
        zh_hant: "沒有更改更新頻道。",
    }
    AutoUpdateNotChanged {
        en: "Automatic updates weren’t changed.",
        zh_hant: "沒有更改自動更新。",
    }
    AskToJoinBeta {
        en: "Join Beta?",
        zh_hant: "要加入 Beta 嗎？",
    }
    WhatJoiningBetaDoes {
        en: "This host will get new versions earlier, but they may be less stable.",
        zh_hant: "這台主機會更早拿到新版，但可能比較不穩定。",
    }
    JoinBeta {
        en: "Join Beta",
        zh_hant: "加入 Beta",
    }
    AskToLeaveBeta {
        en: "Switch Back to Stable?",
        zh_hant: "要切回穩定版嗎？",
    }
    WhatLeavingBetaDoes {
        en: "The host won’t go back to an older version right away. It switches when a new stable version comes out.",
        zh_hant: "主機不會馬上退回舊版，等穩定版出了新版本才會換過去。",
    }
    LeaveBeta {
        en: "Switch Back to Stable",
        zh_hant: "切回穩定版",
    }
    BackTo {
        en: "Back to {name}",
        zh_hant: "返回：{name}",
    }
    Status {
        en: "Status",
        zh_hant: "狀態",
    }
    HerdrRuns {
        en: "Running",
        zh_hant: "執行中",
    }
    SettingUp {
        en: "Setting up…",
        zh_hant: "正在設定…",
    }
    HerdrTooOldInBrief {
        en: "Too old",
        zh_hant: "太舊",
    }
    HerdrNotInstalled {
        en: "Not installed",
        zh_hant: "未安裝",
    }
    HerdrDoesNotRun {
        en: "Not running",
        zh_hant: "沒有啟動",
    }
    HerdrUnknown {
        en: "Unknown",
        zh_hant: "不明",
    }
    WhatHerdrIs {
        en: "Purrdr shows the agents that run in herdr 0.9.0 or later. This page only affects chats started in herdr, not chats in Orca.",
        zh_hant: "Purrdr 顯示在 herdr 裡執行的 Agent，需要 herdr 0.9.0 以上。這一頁只影響在 herdr 裡開的聊天，Orca 的聊天不受影響。",
    }
    HerdrNeedsHostUpdate {
        en: "This host can’t do it for you. Updating the host service may help.",
        zh_hant: "這台主機還不能代為處理。更新主機服務後，也許就能從這裡處理。",
    }
    InstallHerdrThere {
        en: "Install herdr on the Host",
        zh_hant: "請在主機上安裝 herdr",
    }
    StartHerdrThere {
        en: "Start herdr on the Host",
        zh_hant: "請在主機上啟動 herdr",
    }
    RunThisOn {
        en: "Run this on {name}:",
        zh_hant: "請在「{name}」執行：",
    }
    OrRunThisOn {
        en: "If it keeps failing, run this on {name}:",
        zh_hant: "一直失敗時，請在「{name}」執行：",
    }
    OnMacAndLinux {
        en: "macOS or Linux",
        zh_hant: "macOS 或 Linux 主機",
    }
    OnWindows {
        en: "Windows (PowerShell)",
        zh_hant: "Windows 主機（PowerShell）",
    }
    StartingHerdr {
        en: "Starting herdr on {name}…",
        zh_hant: "正在「{name}」啟動 herdr…",
    }
    InstallingHerdr {
        en: "Installing herdr on {name}…",
        zh_hant: "正在「{name}」安裝 herdr…",
    }
    PageUpdatesItself {
        en: "This page updates when it’s done.",
        zh_hant: "完成後，這一頁會自己更新。",
    }
    StartsByItself {
        en: "It starts by itself when it’s done, and this page updates.",
        zh_hant: "裝好後會自動啟動，這一頁會自己更新。",
    }
    CannotTellAboutHerdr {
        en: "The host can’t tell whether herdr is running.",
        zh_hant: "主機無法判斷 herdr 有沒有在執行。",
    }
    NoHerdrOnHost {
        en: "herdr Isn’t Installed on This Host",
        zh_hant: "這台主機沒有安裝 herdr",
    }
    PurrdrCanInstallHerdr {
        en: "Purrdr can install it for you. If you already use Orca, you don’t need it.",
        zh_hant: "Purrdr 可以幫你安裝。已經用 Orca 的話，不裝也沒關係。",
    }
    HerdrIsStopped {
        en: "herdr Isn’t Running",
        zh_hant: "herdr 沒有啟動",
    }
    ChatsWaitForHerdr {
        en: "Chats started in herdr won’t update for now.",
        zh_hant: "在 herdr 裡開的聊天暫時不會更新。",
    }
    HerdrIsTooOld {
        en: "herdr {name} Is Too Old",
        zh_hant: "herdr {name} 太舊",
    }
    HerdrNeedsNewer {
        en: "Purrdr needs 0.9.0 or later. Chats on this host don’t show until you update.",
        zh_hant: "Purrdr 需要 0.9.0 以上。更新前看不到這台主機的聊天。",
    }
    NotSureHerdrStarted {
        en: "Not sure the host started doing it.",
        zh_hant: "不確定主機有沒有開始處理。",
    }
    HerdrWasNotInstalled {
        en: "herdr wasn’t installed.",
        zh_hant: "沒有安裝 herdr。",
    }
    HerdrDidNotStart {
        en: "herdr didn’t start.",
        zh_hant: "herdr 沒有啟動成功。",
    }
    HerdrNotDownloaded {
        en: "The host couldn’t download it. Make sure the host is online, then try again.",
        zh_hant: "主機下載不到。請確認主機有連上網路，再試一次。",
    }
    HerdrNotVerified {
        en: "The download was incomplete or had been changed, so it wasn’t used. Try again.",
        zh_hant: "下載的檔案不完整或被改過，所以沒有使用。請再試一次。",
    }
    HerdrNotPermitted {
        en: "The host doesn’t have permission to write there.",
        zh_hant: "主機沒有寫入的權限。",
    }
    HerdrSystemUnsupported {
        en: "herdr’s installer doesn’t support this host’s system.",
        zh_hant: "herdr 的安裝程式不支援這台主機的系統。",
    }
    HerdrInstalledNotStarted {
        en: "It’s installed, but it couldn’t be started.",
        zh_hant: "已經安裝，但沒辦法啟動。",
    }
    HerdrTookTooLong {
        en: "It took too long, so the host stopped.",
        zh_hant: "花的時間太久，主機已經停止。",
    }
    HerdrFailedSomehow {
        en: "Something else on the host got in the way.",
        zh_hant: "主機上有其他問題。",
    }
    InstallHerdrEllipsis {
        en: "Install herdr…",
        zh_hant: "安裝 herdr…",
    }
    AskToInstallHerdr {
        en: "Install herdr on {name}?",
        zh_hant: "要在「{name}」安裝 herdr 嗎？",
    }
    WhatInstallingHerdrDoes {
        en: "The host downloads herdr’s official installer, runs it, and then starts herdr. Your projects aren’t changed.",
        zh_hant: "主機會下載 herdr 官方的安裝程式並執行，裝好後啟動 herdr。不會改變你的專案。",
    }
    Install {
        en: "Install",
        zh_hant: "安裝",
    }
    StartHerdrEllipsis {
        en: "Start herdr…",
        zh_hant: "啟動 herdr…",
    }
    AskToStartHerdr {
        en: "Start herdr on {name}?",
        zh_hant: "要在「{name}」啟動 herdr 嗎？",
    }
    WhatStartingHerdrDoes {
        en: "herdr runs in the background on the host. Nothing else on the host is changed.",
        zh_hant: "herdr 會在主機的背景執行，主機上的其他東西不會改變。",
    }
    Start {
        en: "Start",
        zh_hant: "啟動",
    }
    AgentIntegration {
        en: "Agent Integration",
        zh_hant: "Agent 整合",
    }
    AgentsOn {
        en: "{count} on",
        zh_hant: "{count} 種已開啟",
    }
    NoAgentOn {
        en: "None on",
        zh_hant: "都沒有開啟",
    }
    OnlyToLook {
        en: "View only",
        zh_hant: "只能查看",
    }
    UpdateHostServiceFirst {
        en: "Update the host service first",
        zh_hant: "要先更新主機服務",
    }
    AgentsNeedHostUpdate {
        en: "Update the host service to change this from Purrdr.",
        zh_hant: "更新主機服務後，才能從 Purrdr 更改這個。",
    }
    UpdateHostServiceEllipsis {
        en: "Update Host Service…",
        zh_hant: "更新主機服務…",
    }
    WhatAgentIntegrationIs {
        en: "Turning one on sets up that agent on this host so chats, approvals, and usage work. Turning it off puts things back, unless another device still uses it. Reading plan usage goes on and off with it. There’s no separate switch.",
        zh_hant: "打開後，Purrdr 會在這台主機設定好這種 Agent，讓聊天、核准與用量正常運作；關閉會還原。其他裝置還在使用時會保留。方案用量的讀取也跟著一起打開或關閉，沒有另外的開關。",
    }
    TurningOffAgent {
        en: "Turning off…",
        zh_hant: "正在關閉…",
    }
    AgentWasNotTurnedOn {
        en: "It wasn’t turned on.",
        zh_hant: "沒有打開。",
    }
    AgentWasNotTurnedOff {
        en: "It wasn’t turned off and is still in use.",
        zh_hant: "沒有關閉，仍在使用。",
    }
    AgentNotSetUp {
        en: "Setup didn’t finish.",
        zh_hant: "沒有設定完成。",
    }
    AgentIsBlocked {
        en: "A setting on the host blocks this.",
        zh_hant: "被主機上的設定擋住了。",
    }
    AgentNeedsRestart {
        en: "Quit {name} on the host, then open it again.",
        zh_hant: "請在主機上關掉 {name} 再重新開啟。",
    }
    OneOtherDevice {
        en: "1 other device also uses this",
        zh_hant: "另外 1 台裝置也在使用",
    }
    OtherDevices {
        en: "{count} other devices also use this",
        zh_hant: "另外 {count} 台裝置也在使用",
    }
    AgentFound {
        en: "Found on the host",
        zh_hant: "在主機上找到",
    }
    AgentNotFound {
        en: "Not found on the host",
        zh_hant: "在主機上沒找到",
    }
    IfItKeepsFailing {
        en: "If it keeps failing, run this on the host:",
        zh_hant: "一直失敗時，請在主機上執行：",
    }
    AgentNeedsHerdr {
        en: "herdr isn’t installed on the host. Install it first.",
        zh_hant: "主機上沒有安裝 herdr，請先安裝。",
    }
    AgentNeedsNewerHerdr {
        en: "herdr on the host is too old. Update it first.",
        zh_hant: "主機上的 herdr 太舊，請先更新。",
    }
    AgentHasNoSettings {
        en: "Purrdr can’t find {name} on the host. Install it, open it once, then try again.",
        zh_hant: "在主機上找不到 {name}。請先安裝並打開一次，再試一次。",
    }
    HerdrDoesNotKnowAgent {
        en: "herdr on the host doesn’t support {name}.",
        zh_hant: "主機上的 herdr 不支援 {name}。",
    }
    ClaudeSettingsBlock {
        en: "A Claude Code setting on the host blocks this, and Purrdr can’t change it. Change that setting, then turn this off and on again.",
        zh_hant: "這台主機的 Claude Code 設定擋住了這個，Purrdr 不能改。請先改掉那項設定，再把這裡關掉重新打開。",
    }
    AgentSettingsUnreadable {
        en: "The {name} settings on the host can’t be read. Fix or delete that file, then turn this off and on again.",
        zh_hant: "主機上 {name} 的設定檔讀不懂。請修好或刪掉那個檔案，再把這裡關掉重新打開。",
    }
    AgentSettingsNotEditable {
        en: "The {name} settings on the host can’t be changed. Make that file editable, then turn this off and on again.",
        zh_hant: "主機上 {name} 的設定檔不能修改。請讓它可以編輯，再把這裡關掉重新打開。",
    }
    AntigravityApprovals {
        en: "Antigravity approval",
        zh_hant: "Antigravity 核准",
    }
    AntigravityUsage {
        en: "Antigravity usage",
        zh_hant: "Antigravity 用量",
    }
    TryAgentAgain {
        en: "Try {name} Again",
        zh_hant: "再試一次 {name}",
    }
    CheckAgentAgain {
        en: "Check {name} Again",
        zh_hant: "重新檢查 {name}",
    }
    PairedDevices {
        en: "Paired Devices",
        zh_hant: "已配對裝置",
    }
    UnnamedDevice {
        en: "Unnamed Device",
        zh_hant: "未命名的裝置",
    }
    ThisDevice {
        en: "This computer",
        zh_hant: "這台電腦",
    }
    ReadOnlyInBrief {
        en: "Read-only",
        zh_hant: "唯讀",
    }
    PairedOn {
        en: "Paired {name}",
        zh_hant: "配對於 {name}",
    }
    ConnectedNowBy {
        en: "Connected now: {name}",
        zh_hant: "現在連線中：{name}",
    }
    AnotherWay {
        en: "Another way",
        zh_hant: "其他方式",
    }
    LastConnectedAt {
        en: "Last connected {name}",
        zh_hant: "最後連線：{name}",
    }
    NeverConnected {
        en: "Never connected",
        zh_hant: "從未連線",
    }
    HowToRemoveThisComputer {
        en: "To remove this computer, use Remove Host… at the bottom of the host page.",
        zh_hant: "要移除這台電腦，請用主機頁最下面的「移除主機…」。",
    }
    LastConnectedNeedsUpdate {
        en: "Update the host service to see when each device last connected.",
        zh_hant: "更新主機服務後，就能看到每台裝置最後連線的時間。",
    }
    DevicesNeedHostUpdate {
        en: "Update the host service to see paired devices.",
        zh_hant: "更新主機服務後，才能查看已配對裝置。",
    }
    CouldNotLoadDevices {
        en: "Couldn’t Load the Devices",
        zh_hant: "無法載入裝置清單",
    }
    ClearAuthorization {
        en: "Clear Authorization…",
        zh_hant: "清除授權…",
    }
    ClearAuthorizationOf {
        en: "Clear Authorization of {name}",
        zh_hant: "清除「{name}」的授權",
    }
    ClearingDevice {
        en: "Clearing…",
        zh_hant: "正在清除…",
    }
    Clear {
        en: "Clear",
        zh_hant: "清除",
    }
    AskToClearDevice {
        en: "Clear the Authorization for “{name}”?",
        zh_hant: "要清除「{name}」的授權嗎？",
    }
    WhatClearingDoes {
        en: "This device can’t connect to this host until it’s paired again.",
        zh_hant: "清除後，這台裝置要重新配對才能再連上這台主機。",
    }
    WhatClearingAConnectedOneDoes {
        en: "This device is connected right now and will be disconnected. It can’t connect to this host until it’s paired again.",
        zh_hant: "這台裝置現在正在連線，清除後會斷線，要重新配對才能再連上這台主機。",
    }
    AskToClearDevices {
        en: "Clear the Authorizations for {count} Devices?",
        zh_hant: "要清除 {count} 台裝置的授權嗎？",
    }
    WhatClearingManyDoes {
        en: "These devices can’t connect to this host until they’re paired again.",
        zh_hant: "清除後，這些裝置要重新配對才能再連上這台主機。",
    }
    SomeAreConnected {
        en: "Some of them are connected right now and will be disconnected.",
        zh_hant: "其中有裝置現在正在連線，清除後會斷線。",
    }
    SelectDevicesEllipsis {
        en: "Select Devices…",
        zh_hant: "選取多台…",
    }
    SelectDevicesToClear {
        en: "Select the devices to clear",
        zh_hant: "選擇要清除的裝置",
    }
    DevicesSelected {
        en: "{count} selected",
        zh_hant: "已選 {count} 台",
    }
    ClearSelectedEllipsis {
        en: "Clear Selected…",
        zh_hant: "清除已選的裝置…",
    }
    ThisCannotBeSelected {
        en: "This computer can’t be selected. Use Remove Host… instead.",
        zh_hant: "不能選這台電腦，請用「移除主機…」。",
    }
    ClearedOneDevice {
        en: "Cleared 1 Device",
        zh_hant: "已清除 1 台裝置的授權",
    }
    ClearedDevices {
        en: "Cleared {count} Devices",
        zh_hant: "已清除 {count} 台裝置的授權",
    }
    SomeNotCleared {
        en: "{done} Cleared, {count} Not Cleared",
        zh_hant: "已清除 {done} 台，{count} 台沒有清除",
    }
    NoneCleared {
        en: "{count} Devices Weren’t Cleared",
        zh_hant: "{count} 台裝置都沒有清除",
    }
    WereCleared {
        en: "Cleared: {name}.",
        zh_hant: "已清除：{name}。",
    }
    WereNotCleared {
        en: "Not cleared: {name}.",
        zh_hant: "沒有清除：{name}。",
    }
    DeviceNotCleared {
        en: "Not cleared.",
        zh_hant: "沒有清除。",
    }
    DeviceMaybeCleared {
        en: "Not sure whether it was cleared. The list reloads once connected.",
        zh_hant: "不確定有沒有清除。連上後會重新讀取清單。",
    }
    NotSureDevicesCleared {
        en: "Not Sure Whether {count} Devices Were Cleared",
        zh_hant: "不確定有沒有清除 {count} 台裝置",
    }
    NotClearedTwice {
        en: "The list reloads once connected. It won’t clear them again.",
        zh_hant: "連上後會重新讀取清單，不會再清除一次。",
    }
    InstallGuide {
        en: "Install Guide",
        zh_hant: "安裝說明",
    }
    InstallHostService {
        en: "Install the Host Service",
        zh_hant: "安裝主機服務",
    }
    HostHasNoService {
        en: "You’re signed in to {name} over SSH, but it doesn’t have the host service. Purrdr can install it for you. This is what changes:",
        zh_hant: "已經用 SSH 登入 {name}，但那台主機還沒有主機服務。Purrdr 可以幫你安裝，會做這些事：",
    }
    InstallsInFolder {
        en: "Install the host service in {name}",
        zh_hant: "把主機服務安裝到 {name}",
    }
    ForThisAccountOnly {
        en: "For this account only. No administrator access needed",
        zh_hant: "只用這個帳號，不需要系統管理員權限",
    }
    AddsTheCommand {
        en: "Add the purrdr command",
        zh_hant: "加入 purrdr 指令",
    }
    ChangesTheShellPath {
        en: "Adds its location to your shell settings",
        zh_hant: "在 shell 的設定檔加上它的位置",
    }
    StartsAtLogin {
        en: "Start it when you sign in",
        zh_hant: "登入時自動啟動",
    }
    ComesBackAfterRestart {
        en: "Adds a login item so it comes back after a restart",
        zh_hant: "加入一個登入項目，關機後會自己恢復",
    }
    UpdatesByItself {
        en: "Turn on automatic updates",
        zh_hant: "自動更新",
    }
    CanBeTurnedOffLater {
        en: "You can turn this off later on the host page",
        zh_hant: "之後可以在主機頁關閉",
    }
    AddsAHerdrShortcut {
        en: "Add a herdr shortcut",
        zh_hant: "加入 herdr 的快捷鍵",
    }
    ShortcutOpensPairing {
        en: "Opens the pairing screen from herdr",
        zh_hant: "在 herdr 裡打開配對畫面",
    }
    WhatStaysTheSame {
        en: "Your agents and projects aren’t changed. You can remove it later on the host page.",
        zh_hant: "不會改變 Agent 或你的專案。之後可以在主機頁移除。",
    }
    InstallingHostService {
        en: "Installing the Host Service…",
        zh_hant: "正在安裝主機服務…",
    }
    InstallSteps {
        en: "Install Steps",
        zh_hant: "安裝步驟",
    }
    LooksAtTheHost {
        en: "Look at the host",
        zh_hant: "查看主機",
    }
    DownloadsAndInstalls {
        en: "Download, verify, and install",
        zh_hant: "下載、核對並安裝",
    }
    ChecksItStarted {
        en: "Make sure it started",
        zh_hant: "確認已經啟動",
    }
    KeepThisComputerConnected {
        en: "Keep this computer connected. If you cancel, Purrdr stops waiting, but the host may still finish installing.",
        zh_hant: "請保持這台電腦的連線。按「取消」後 Purrdr 不再等，但主機可能會繼續裝完。",
    }
    LookingAfterCutOff {
        en: "SSH dropped. Purrdr is looking at the host for the result and won’t install again.",
        zh_hant: "SSH 中斷了。Purrdr 正在看主機上的結果，不會再安裝一次。",
    }
    HostServiceInstalled {
        en: "The Host Service Is Installed",
        zh_hant: "主機服務安裝好了",
    }
    NextAddTheHost {
        en: "Next, add this host to Purrdr.",
        zh_hant: "接著把這台主機加到 Purrdr。",
    }
    WasNotInstalled {
        en: "Not Installed",
        zh_hant: "沒有安裝",
    }
    InstallerNotDownloaded {
        en: "The host couldn’t download the installer, and nothing on it was changed. Make sure it’s online, then try again.",
        zh_hant: "主機下載不到安裝檔，主機上沒有任何改變。請確認主機有連上網路，再試一次。",
    }
    InstallerNotVerified {
        en: "The download didn’t match what was published, so the host didn’t install it. Try again later.",
        zh_hant: "下載的檔案和發行的不一樣，所以主機沒有安裝。請稍後再試一次。",
    }
    CouldNotStartAtLogin {
        en: "The host couldn’t set the host service to start when you sign in, so it wasn’t installed. On a Mac, sign in to the desktop first. On Linux, make sure systemctl --user works.",
        zh_hant: "主機沒辦法設定登入時啟動，所以沒有安裝。Mac 請先登入桌面；Linux 請確認 systemctl --user 可以使用。",
    }
    InstallerStopped {
        en: "The installer stopped before it finished. Fix what the host says, then try again.",
        zh_hant: "安裝程式沒有做完就停了。請照主機回報的原因處理，再試一次。",
    }
    HostStillHasNoService {
        en: "The host doesn’t have the host service yet. If you try again, Purrdr installs it.",
        zh_hant: "主機上還沒有主機服務。再試一次會重新安裝。",
    }
    HostServiceDidNotStart {
        en: "The Host Service Didn’t Start",
        zh_hant: "主機服務沒有啟動",
    }
    InstalledButNotStarted {
        en: "It’s installed but didn’t start. Run this on the host, then check again:",
        zh_hant: "已經安裝，但沒有啟動。請在主機上執行下面的指令，再重新檢查：",
    }
    StoppedWaiting {
        en: "Purrdr Stopped Waiting",
        zh_hant: "已經不再等待安裝",
    }
    InstallMayGoOn {
        en: "The host may still finish installing. Check Again only looks at the host and doesn’t install again.",
        zh_hant: "主機可能會繼續裝完。重新檢查只會看主機上的狀態，不會再安裝一次。",
    }
    NotSureItWasInstalled {
        en: "Not Sure It Was Installed",
        zh_hant: "不確定有沒有裝好",
    }
    CheckingDoesNotInstall {
        en: "SSH dropped partway through. Check Again only looks at the host and doesn’t install again.",
        zh_hant: "安裝到一半時 SSH 中斷。重新檢查只會看主機上的狀態，不會再安裝一次。",
    }
    CannotInstallHere {
        en: "Can’t Install on This Host",
        zh_hant: "沒辦法在這台主機上安裝",
    }
    FollowTheGuideThere {
        en: "Purrdr can’t install it on this kind of host. Follow the install guide on the host.",
        zh_hant: "Purrdr 沒辦法在這種主機上安裝。請在主機上照安裝說明操作。",
    }
    InstallHereOnMac {
        en: "The host service isn’t installed on this computer yet. Paste this command in Terminal. Purrdr doesn’t run it for you. When it’s done, choose Check Again.",
        zh_hant: "這台電腦還沒有安裝主機服務。在「終端機」貼上這行指令。Purrdr 不會自己執行，裝好後按「重新檢查」。",
    }
    InstallHereOnWindows {
        en: "The host service isn’t installed on this computer yet. Paste this command in PowerShell. Purrdr doesn’t run it for you. When it’s done, choose Check Again.",
        zh_hant: "這台電腦還沒有安裝主機服務。在 PowerShell 貼上這行指令。Purrdr 不會自己執行，裝好後按「重新檢查」。",
    }
    InstallHereOnLinux {
        en: "The host service isn’t installed on this computer yet. Paste this command in a terminal. Purrdr doesn’t run it for you. When it’s done, choose Check Again.",
        zh_hant: "這台電腦還沒有安裝主機服務。在終端機貼上這行指令。Purrdr 不會自己執行，裝好後按「重新檢查」。",
    }
    RemoveHostService {
        en: "Remove the Host Service",
        zh_hant: "移除主機服務",
    }
    RemoveHostServiceEllipsis {
        en: "Remove the Host Service…",
        zh_hant: "移除主機服務…",
    }
    AskToRemoveHostService {
        en: "Remove the Host Service?",
        zh_hant: "要移除主機服務嗎？",
    }
    ReinstallAfterRemoving {
        en: "After removing it, reinstall it to use this host in Purrdr again.",
        zh_hant: "移除後，要重新安裝才能再用 Purrdr 連這台主機。",
    }
    WhatRemovingTheServiceDoes {
        en: "After removing it, this host can’t be used in Purrdr until you reinstall the host service. All paired devices will disconnect and must be paired again. herdr and its agents aren’t affected.",
        zh_hant: "移除後，在重新安裝主機服務之前，Purrdr 無法使用這台主機。所有已配對的裝置都會斷線，要重新配對。herdr 與上面的 Agent 不受影響。",
    }
    RemovingHostService {
        en: "Removing the host service…",
        zh_hant: "正在移除主機服務…",
    }
    ConnectionEndsThen {
        en: "The connection ends when it’s done.",
        zh_hant: "完成後連線會中斷。",
    }
    ServiceWasRemoved {
        en: "Host service removed.",
        zh_hant: "已移除主機服務。",
    }
    ServiceIsGone {
        en: "Removed",
        zh_hant: "已移除",
    }
    HostStaysInTheList {
        en: "The host stays in your list. Reinstall to use it again, or remove the host.",
        zh_hant: "主機還留在清單裡。要再使用，請重新安裝；不用了可以移除主機。",
    }
    ReinstallEllipsis {
        en: "Reinstall…",
        zh_hant: "重新安裝…",
    }
    NotSureItWasRemoved {
        en: "Not Sure It Was Removed",
        zh_hant: "不確定有沒有移除",
    }
    SeeOnTheHost {
        en: "The connection dropped before the host replied. Run this on the host to check.",
        zh_hant: "送出後連線中斷，主機沒有回覆。請在主機上執行下面的指令確認。",
    }
    ServiceWasNotRemoved {
        en: "The host service wasn’t removed.",
        zh_hant: "沒有移除主機服務。",
    }
    RemoveItOnTheHost {
        en: "Run this on the host:",
        zh_hant: "請在主機上執行：",
    }
    NewDevice {
        en: "New Device",
        zh_hant: "新裝置",
    }
    NewDeviceAsks {
        en: "A new device wants to join your host.",
        zh_hant: "有新裝置想加入你的主機。",
    }
    NewDeviceWantsToJoin {
        en: "A New Device Wants to Join Your Host",
        zh_hant: "有新裝置想加入你的主機",
    }
    OnlyYourOwnDevice {
        en: "Allow it only if this is your own device.",
        zh_hant: "只有這是你自己的裝置時才允許。",
    }
    NewDeviceHost {
        en: "Host: {name}",
        zh_hant: "主機：{name}",
    }
    OneOfSeveralDevices {
        en: "1 of {count}",
        zh_hant: "第 1 台，共 {count} 台",
    }
    TypeTheCodeItShows {
        en: "Look at the new device. Type the 6-digit code it shows.",
        zh_hant: "看一下新裝置，輸入它顯示的 6 位數驗證碼。",
    }
    CodeOnTheNewDevice {
        en: "6-digit code on the new device",
        zh_hant: "新裝置上的 6 位數驗證碼",
    }
    NewDeviceCodeIsWrong {
        en: "That number doesn’t match. Check the new device and try again.",
        zh_hant: "數字不一樣。看一下新裝置再試一次。",
    }
    NewDeviceAnswerNotSent {
        en: "Your answer didn’t go through.",
        zh_hant: "你的回答沒有送出去。",
    }
    NewDeviceEndsSoon {
        en: "This request ends after 10 minutes.",
        zh_hant: "10 分鐘內沒有處理就會失效。",
    }
    DontAllow {
        en: "Don’t Allow",
        zh_hant: "不允許",
    }
    AllowDevice {
        en: "Allow",
        zh_hant: "允許",
    }
    AllowingDevice {
        en: "Allowing…",
        zh_hant: "正在允許…",
    }
    NewDeviceTimedOut {
        en: "This Request Timed Out",
        zh_hant: "這個請求已經逾時",
    }
    NobodyAnsweredNewDevice {
        en: "No one answered within 10 minutes, so “{name}” wasn’t added. It can try again with a new pairing code.",
        zh_hant: "10 分鐘內沒有人處理，「{name}」沒有加入。它可以用新的配對碼再試一次。",
    }
    NewDeviceHandledElsewhere {
        en: "Already Handled on Another Device",
        zh_hant: "已經在其他裝置上處理",
    }
    SeeItInPairedDevices {
        en: "See the result in Paired Devices on the host page.",
        zh_hant: "可以在主機頁的「已配對裝置」查看結果。",
    }
    NewDeviceNotAdded {
        en: "Not Added",
        zh_hant: "沒有加入",
    }
    NewDeviceCanceledOrRefused {
        en: "“{name}” wasn’t added. The new device canceled, or it wasn’t allowed somewhere else.",
        zh_hant: "「{name}」沒有加入。新裝置取消了，或已經在別的地方按了「不允許」。",
    }
    TooManyWrongDeviceCodes {
        en: "Too many wrong numbers, so “{name}” wasn’t added. It can try again with a new pairing code.",
        zh_hant: "驗證碼輸入錯太多次，「{name}」沒有加入。它可以用新的配對碼再試一次。",
    }
    NotSureItWasAllowed {
        en: "Not Sure It Was Allowed",
        zh_hant: "不確定有沒有允許",
    }
    SeeWhetherItConnected {
        en: "Couldn’t tell whether your answer got through. Check whether the new device connected.",
        zh_hant: "不確定有沒有送到，請看新裝置有沒有連上。",
    }
    NotSureItWasRefused {
        en: "Not Sure It Was Refused",
        zh_hant: "不確定有沒有拒絕",
    }
    NewDeviceNoLongerWaits {
        en: "This Request Is No Longer Waiting",
        zh_hant: "這個請求已經結束",
    }
    NewDeviceEndedWhileAway {
        en: "“{name}” is no longer waiting, but Purrdr doesn’t know why. See the result in Paired Devices on the host page.",
        zh_hant: "「{name}」已經不再等候，但不知道結果。可以在主機頁的「已配對裝置」查看。",
    }
    NamedDeviceWantsToJoin {
        en: "“{name}” wants to join this host",
        zh_hant: "「{name}」想加入這台主機",
    }
    AnswerNewDeviceEllipsis {
        en: "Answer…",
        zh_hant: "處理…",
    }
    SomeDeviceWaits {
        en: "A new device is waiting",
        zh_hant: "有新裝置在等你處理",
    }
    ReadOnlyCannotApprove {
        en: "This computer is paired read-only, so it can’t approve new devices. Use another paired device, or do it on the host.",
        zh_hant: "這台電腦以唯讀方式配對，不能核准新裝置。請用另一台已配對的裝置，或在主機上處理。",
    }
    ApprovingNeedsHostUpdate {
        en: "Update the host service to approve new devices here.",
        zh_hant: "更新主機服務後，才能在這裡核准新裝置。",
    }
    UpdateHerdrEllipsis {
        en: "Update herdr…",
        zh_hant: "更新 herdr…",
    }
    AskToUpdateHerdr {
        en: "Update herdr?",
        zh_hant: "要更新 herdr 嗎？",
    }
    WhatUpdatingHerdrDoes {
        en: "Purrdr updates herdr on this host from {old} to {name}. Updating doesn’t interrupt agents, but herdr has to restart to use the new version, and that interrupts the agents running in it.",
        zh_hant: "Purrdr 會把這台主機上的 herdr 從 {old} 更新到 {name}。更新本身不會中斷 Agent，但要重新啟動 herdr 才會使用新版本，到時候正在執行的 Agent 會中斷。",
    }
    UpdatingHerdr {
        en: "Updating herdr on {name}…",
        zh_hant: "正在更新「{name}」上的 herdr…",
    }
    HerdrWasUpdated {
        en: "herdr was updated.",
        zh_hant: "herdr 已更新。",
    }
    RestartHerdrThere {
        en: "Restart herdr on the host, then check again. Restarting interrupts the agents running in it.",
        zh_hant: "請在主機上重新啟動 herdr，再重新檢查。重新啟動會中斷正在執行的 Agent。",
    }
    HerdrWasNotUpdated {
        en: "Couldn’t update herdr.",
        zh_hant: "無法更新 herdr。",
    }
    NotSureHerdrUpdated {
        en: "Not Sure herdr Was Updated",
        zh_hant: "不確定 herdr 有沒有更新",
    }
    CheckingReadsHerdr {
        en: "Check Again reads the current version and doesn’t update again.",
        zh_hant: "重新檢查會讀取目前的版本，不會再更新一次。",
    }
    UpdateHerdrThere {
        en: "Update herdr on the Host",
        zh_hant: "請在主機上更新 herdr",
    }
    HerdrUpdateNeedsHost {
        en: "Update the host service to update herdr from here.",
        zh_hant: "更新主機服務後，就能從這裡更新 herdr。",
    }
    HerdrFromPackages {
        en: "herdr was installed with a package manager on this host, so Purrdr doesn’t update it.",
        zh_hant: "這台主機的 herdr 是用套件管理工具安裝的，Purrdr 不代為更新。",
    }
    HerdrNeedsAdmin {
        en: "The host service can’t write to the place where herdr is installed.",
        zh_hant: "主機服務沒有 herdr 安裝位置的寫入權限。",
    }
    HerdrMustStop {
        en: "The new version can’t work with the herdr that’s running. It has to be stopped to update, and the agents and terminals in it end too.",
        zh_hant: "新版接不上正在執行的 herdr。更新要先結束它，裡面的 Agent 與終端機也會一起結束。",
    }
    AgentMayNotWrite {
        en: "The host service doesn’t have permission to change the settings. Give the account it runs as permission to write there, then try again.",
        zh_hant: "主機服務沒有權限更改設定。請讓執行主機服務的帳號可以寫入，再試一次。",
    }
    CutOffWhileClearing {
        en: "The connection dropped before it was cleared. Try again.",
        zh_hant: "還沒清除就斷線了，請再試一次。",
    }
    NotSureOneCleared {
        en: "Not Sure Whether 1 Device Was Cleared",
        zh_hant: "不確定有沒有清除 1 台裝置",
    }
    OtherChangesToo {
        en: "Other changes on the host",
        zh_hant: "主機上的其他變更",
    }
    SeeTheGuideForThem {
        en: "The install guide lists them",
        zh_hant: "安裝說明列出了內容",
    }
    InstallCutOff {
        en: "SSH dropped before installing finished, and the host service isn’t there. Trying again installs it from the start.",
        zh_hant: "安裝完成前 SSH 就中斷了，主機上沒有主機服務。再試一次會從頭安裝。",
    }
    MayStillBeInstalling {
        en: "The host service isn’t there yet, but the host may still be installing it. Wait a moment, then check again. To start over, cancel and connect to the host again.",
        zh_hant: "主機上還沒有主機服務，但可能還在安裝。請稍等再重新檢查。要重新開始，請取消後再連線一次。",
    }
    RemovalCutOff {
        en: "The connection dropped before it finished, and the host service is still there.",
        zh_hant: "完成前連線就中斷了，主機服務還在主機上。",
    }
    LeadsToAnotherHost {
        en: "This SSH connection now leads to a different host, so Purrdr changed nothing. Fix the connection, or run this on the right host:",
        zh_hant: "這個 SSH 連線現在連到另一台主機，所以 Purrdr 沒有做任何變更。請修正連線，或在正確的主機上執行：",
    }
    HostNotConfirmed {
        en: "Purrdr couldn’t make sure this SSH connection leads to the same host, so it changed nothing. Test the connection, or run this on the host:",
        zh_hant: "無法確認這個 SSH 連線連到的是同一台主機，所以 Purrdr 沒有做任何變更。請測試連線，或在主機上執行：",
    }
    NothingToRemoveThere {
        en: "There’s no installed host service for the user this SSH connection signs in as. Check which user installed it on the host.",
        zh_hant: "這個 SSH 連線登入的使用者沒有安裝主機服務。請在主機上確認是哪個使用者安裝的。",
    }
    HostDoesNotAllowIt {
        en: "The host doesn’t allow this change. Run this on the host:",
        zh_hant: "主機不允許這項變更。請在主機上執行：",
    }
    ServiceBeingRemoved {
        en: "Removing…",
        zh_hant: "正在移除…",
    }
    ServiceMaybeRemoved {
        en: "Not sure it was removed",
        zh_hant: "不確定有沒有移除",
    }
    ServiceIsMissing {
        en: "Not installed",
        zh_hant: "沒有安裝",
    }
    ReinstallToUseIt {
        en: "The host service isn’t on this host any more. Reinstall to use the host again, or remove the host.",
        zh_hant: "這台主機上已經沒有主機服務。要再使用，請重新安裝；不用了可以移除主機。",
    }
    HostHasNoServiceNow {
        en: "This Host Has No Host Service",
        zh_hant: "這台主機沒有主機服務",
    }
    NotSureAnswerArrived {
        en: "Purrdr isn’t sure your answer got through. Check whether the new device connected, or answer again.",
        zh_hant: "不確定你的回答有沒有送到。請看新裝置有沒有連上，或再回答一次。",
    }
    HerdrUpdateWayUnknown {
        en: "This host can’t tell how herdr was installed, so Purrdr doesn’t update it.",
        zh_hant: "這台主機看不出 herdr 是怎麼安裝的，Purrdr 不代為更新。",
    }
    HerdrMayBeUpdatedAgain {
        en: "The host isn’t updating it now, and there’s no result from last time. You can update it again.",
        zh_hant: "主機現在沒有在更新，也沒有上次的結果。可以再更新一次。",
    }
    NoServiceThereYet {
        en: "The Host Service Isn’t There Yet",
        zh_hant: "還沒看到主機服務",
    }
    NeedsTheHost {
        en: "Connect to the host to see or change {names}.",
        zh_hant: "連上主機後才能查看與更改{names}。",
    }
    WorksWithoutTheHost {
        en: "You can change connections, notifications, the name, and the icon now.",
        zh_hant: "連線方式、通知、名稱與圖示現在就能改。",
    }
    Reloading {
        en: "Reloading",
        zh_hant: "正在重新載入",
    }
    Reload {
        en: "Reload",
        zh_hant: "重新載入",
    }
    ReloadingEllipsis {
        en: "Reloading…",
        zh_hant: "正在重新載入…",
    }
    ConversationNotReloaded {
        en: "Couldn’t Update the Chat",
        zh_hant: "無法更新對話",
    }
    TryConversationAgain {
        en: "Try updating the chat again",
        zh_hant: "再試一次更新對話",
    }
    TryChatsAgain {
        en: "Try updating the chats again",
        zh_hant: "再試一次更新聊天",
    }
    TryHostsAgain {
        en: "Try reading the status again",
        zh_hant: "再試一次讀取狀態",
    }
    ShowingWhatWasRead {
        en: "Showing what was read {time}",
        zh_hant: "顯示{time} 的內容",
    }
    OfflineCopy {
        en: "Offline Copy",
        zh_hant: "離線內容",
    }
    OfflineCopyReadAt {
        en: "Read {time}",
        zh_hant: "{time} 的對話",
    }
    ShowingOfflineCopy {
        en: "Showing the offline copy from {time}",
        zh_hant: "顯示{time} 的離線內容",
    }
    ShowingOfflineCopyFirst {
        en: "Showing the offline copy from {time}",
        zh_hant: "先顯示{time} 的離線內容",
    }
    ConversationUpToDate {
        en: "Up to Date",
        zh_hant: "已更新成最新內容",
    }
    EarlierNotKept {
        en: "Earlier messages aren’t on this computer",
        zh_hant: "更早的內容沒有存在這台電腦",
    }
    OfflineWithoutCopy {
        en: "The Host Is Offline and This Chat Has No Offline Copy",
        zh_hant: "這台主機離線，這個聊天也沒有離線內容",
    }
    ChatWithoutCopy {
        en: "This Chat Has No Offline Copy",
        zh_hant: "這個聊天沒有離線內容",
    }
    OpenOnceToReadOffline {
        en: "Open it once when connected to read it offline later.",
        zh_hant: "連上後打開一次，之後離線時就能看。",
    }
    HostNowOffline {
        en: "The Host Is Offline",
        zh_hant: "主機離線",
    }
    OfflineContentIsOff {
        en: "Offline content is off, so chats you’ve read don’t show. You can turn it on in General settings.",
        zh_hant: "離線內容已關閉，所以看不到讀過的對話。可以在設定的「一般」打開。",
    }
    GoToSettings {
        en: "Open Settings",
        zh_hant: "打開設定",
    }
    OfflineContent {
        en: "Offline Content",
        zh_hant: "離線內容",
    }
    KeepOfflineContent {
        en: "Keep Offline Content",
        zh_hant: "保留離線內容",
    }
    WhatOfflineContentDoes {
        en: "Chats you’ve read stay on this computer, so you can read them when a host is offline or after you reopen Purrdr.",
        zh_hant: "讀過的對話存在這台電腦，主機離線或重開 Purrdr 時也看得到。",
    }
    SpaceUsed {
        en: "Used",
        zh_hant: "已使用",
    }
    OfflineSpaceUsed {
        en: "{used} of {most} · {chats}",
        zh_hant: "{used}，共 {most} · {chats}",
    }
    OneChat {
        en: "1 chat",
        zh_hant: "1 個聊天",
    }
    SomeChats {
        en: "{count} chats",
        zh_hant: "{count} 個聊天",
    }
    NothingKeptYet {
        en: "Nothing yet",
        zh_hant: "還沒有內容",
    }
    ClearEllipsis {
        en: "Clear…",
        zh_hant: "清除…",
    }
    ClearOfflineContentButton {
        en: "Clear Offline Content…",
        zh_hant: "清除離線內容…",
    }
    WhatOfflineContentHolds {
        en: "Only the text of chats is kept. Images, attachments, terminal screens, approval requests, and sign-in details aren’t. It isn’t separately encrypted; only your user account on this computer can read it. Up to 200 chats are kept, and the ones you haven’t opened longest go first.",
        zh_hant: "只存對話文字，不存圖片、附件、終端機畫面、等你核准的內容與登入資料。內容沒有另外加密，只有這台電腦上你的使用者帳號能讀取。最多 200 個聊天，最久沒看的先刪除。",
    }
    AskToClearOffline {
        en: "Clear Offline Content?",
        zh_hant: "要清除離線內容嗎？",
    }
    WhatClearingOfflineDoes {
        en: "The offline copies of {chats} are deleted from this computer. Chats on your hosts aren’t affected, and you can read them again once connected.",
        zh_hant: "{chats}的離線內容會從這台電腦刪除。主機上的對話不受影響，連上後可以再讀。",
    }
    AskToTurnOffOffline {
        en: "Turn Off Offline Content?",
        zh_hant: "要關閉離線內容嗎？",
    }
    WhatTurningOffOfflineDoes {
        en: "Offline copies on this computer are deleted right away. You won’t be able to read chats offline, and messages waiting to send are kept in memory only, so they’re lost when you quit Purrdr.",
        zh_hant: "這台電腦上的離線內容會立刻刪除。之後離線時看不到讀過的對話；排隊的訊息只放在記憶體，結束 Purrdr 就會消失。",
    }
    TurnOffAndDelete {
        en: "Turn Off and Delete",
        zh_hant: "關閉並刪除",
    }
    ClearingOffline {
        en: "Clearing offline content…",
        zh_hant: "正在清除離線內容…",
    }
    OfflineCleared {
        en: "Offline content cleared. {size} freed.",
        zh_hant: "離線內容已清除，釋出 {size}。",
    }
    OfflineNotCleared {
        en: "Offline Copies of {chats} Weren’t Deleted",
        zh_hant: "有 {chats}的離線內容沒有刪除",
    }
    OfflineFilesInUse {
        en: "Another program may be using the files. Try again.",
        zh_hant: "檔案可能正在被其他程式使用。請再試一次。",
    }
    NoSpaceForOffline {
        en: "Not Enough Disk Space for New Offline Content",
        zh_hant: "磁碟空間不足，沒有存新的離線內容",
    }
    ResumesWithSpace {
        en: "This resumes by itself after you free up space.",
        zh_hant: "釋出空間後會自動恢復。",
    }
    ClosedUnexpectedly {
        en: "Purrdr Closed Unexpectedly",
        zh_hant: "上次 Purrdr 意外關閉",
    }
    CanSaveLog {
        en: "You can save the diagnostic log.",
        zh_hant: "可以把診斷記錄存成檔案。",
    }
    SaveLogEllipsis {
        en: "Save Log…",
        zh_hant: "儲存記錄…",
    }
    ExportLogEllipsis {
        en: "Export Diagnostic Log…",
        zh_hant: "匯出診斷記錄…",
    }
    ExportLogTitle {
        en: "Export Diagnostic Log",
        zh_hant: "匯出診斷記錄",
    }
    LogStaysHere {
        en: "The log is saved as a file on this computer. Purrdr never uploads it.",
        zh_hant: "記錄會存成這台電腦上的一個檔案。Purrdr 不會上傳。",
    }
    Included {
        en: "Included",
        zh_hant: "包含",
    }
    NotIncluded {
        en: "Not Included",
        zh_hant: "不包含",
    }
    LogHasVersions {
        en: "Purrdr and system versions",
        zh_hant: "Purrdr 與系統版本",
    }
    LogHasUnexpectedCloses {
        en: "When and where it closed",
        zh_hant: "意外關閉的時間與位置",
    }
    LogHasConnections {
        en: "Connection types and error codes",
        zh_hant: "連線方式與錯誤代碼",
    }
    LogHasHostCount {
        en: "Number of hosts",
        zh_hant: "主機數量",
    }
    LogLacksChats {
        en: "Chats and terminal content",
        zh_hant: "對話與終端機內容",
    }
    LogLacksHosts {
        en: "Host names and addresses",
        zh_hant: "主機名稱與位址",
    }
    LogLacksLinks {
        en: "Links",
        zh_hant: "連結",
    }
    LogLacksKeys {
        en: "Accounts, keys, and tokens",
        zh_hant: "帳號、金鑰與權杖",
    }
    SaveEllipsis {
        en: "Save…",
        zh_hant: "儲存…",
    }
    SaveAsEllipsis {
        en: "Save As…",
        zh_hant: "另存新檔…",
    }
    LogSaved {
        en: "The diagnostic log was saved.",
        zh_hant: "診斷記錄已儲存。",
    }
    ShowInFinder {
        en: "Show in Finder",
        zh_hant: "在 Finder 中顯示",
    }
    ShowInExplorer {
        en: "Show in File Explorer",
        zh_hant: "在檔案總管中顯示",
    }
    LogNotSaved {
        en: "The Diagnostic Log Wasn’t Saved",
        zh_hant: "沒有儲存診斷記錄",
    }
    CannotWriteLogThere {
        en: "You can’t write to that folder. Choose another place and try again.",
        zh_hant: "那個資料夾不能寫入。請選別的位置再試一次。",
    }
    ChooseLogPlace {
        en: "Choose a Place…",
        zh_hant: "選擇位置…",
    }
    NoLogYet {
        en: "There’s No Diagnostic Log Yet",
        zh_hant: "目前沒有診斷記錄",
    }
    LogFillsInLater {
        en: "It fills in as you use Purrdr.",
        zh_hant: "使用一陣子之後才會有內容。",
    }
    ChatsNotReloaded {
        en: "Couldn’t update {name} chats",
        zh_hant: "無法更新 {name} 的聊天",
    }
    ChatsOfHostsNotReloaded {
        en: "Couldn’t update chats on {count} hosts",
        zh_hant: "無法更新 {count} 台主機的聊天",
    }
    HostNotRead {
        en: "Couldn’t Read the Status of {name}",
        zh_hant: "讀不到 {name} 的狀態",
    }
    HostsNotRead {
        en: "Couldn’t Read the Status of {count} Hosts",
        zh_hant: "讀不到 {count} 台主機的狀態",
    }
    HostOutOfReach {
        en: "Couldn’t connect to {name}.",
        zh_hant: "{name} 連不上。",
    }
    HostDidNotReport {
        en: "{name} is connected but didn’t report its status.",
        zh_hant: "{name} 有連上，但沒有回報狀態。",
    }
    HostShowsWhatWasRead {
        en: "{name} is connected but didn’t report its status, so this shows its status from {time}.",
        zh_hant: "{name} 有連上，但沒有回報狀態，先顯示{time} 的狀態。",
    }
    NotificationsFromHost {
        en: "Notifications from this host",
        zh_hant: "這台主機的通知",
    }
    NotificationsAreOff {
        en: "Notifications are off on this computer. Turn them on in Notifications first.",
        zh_hant: "這台電腦的通知已關閉。請先到「通知」打開。",
    }
    HostIcon {
        en: "Icon",
        zh_hant: "圖示",
    }
    HostIconIs {
        en: "Icon: {name}",
        zh_hant: "圖示：{name}",
    }
    NameRules {
        en: "Names can be up to 60 characters. With None, the chat list shows only the host name.",
        zh_hant: "名稱最多 60 個字。選「無」時，聊天列表只顯示主機名稱。",
    }
    RemoveThisHost {
        en: "Remove Host…",
        zh_hant: "移除主機…",
    }
    IconDesktop {
        en: "Desktop",
        zh_hant: "桌機",
    }
    IconLaptop {
        en: "Laptop",
        zh_hant: "筆電",
    }
    IconRack {
        en: "Rack",
        zh_hant: "機架",
    }
    IconDisplay {
        en: "Display",
        zh_hant: "螢幕",
    }
    IconBoard {
        en: "Dev Board",
        zh_hant: "開發板",
    }
    IconConsole {
        en: "Game Console",
        zh_hant: "遊戲機",
    }
    IconHome {
        en: "Home",
        zh_hant: "家",
    }
    IconCloud {
        en: "Cloud",
        zh_hant: "雲",
    }
    IconTerminal {
        en: "Terminal",
        zh_hant: "終端機",
    }
    IconNone {
        en: "None",
        zh_hant: "無",
    }
    Reconnecting {
        en: "Reconnecting…",
        zh_hant: "正在重新連線…",
    }
    NameReconnecting {
        en: "Reconnecting to {name}…",
        zh_hant: "正在重新連線 {name}…",
    }
    NameOffline {
        en: "{name} is offline",
        zh_hant: "{name} 離線",
    }
    NameUnreachable {
        en: "Can’t connect to {name}",
        zh_hant: "連不上 {name}",
    }
    NameNotSignedIn {
        en: "Can’t sign in to {name}",
        zh_hant: "無法登入 {name}",
    }
    NameNeedsUpdate {
        en: "{name} needs an update",
        zh_hant: "{name} 需要更新",
    }
    NameNeedsHerdr {
        en: "{name} doesn’t have herdr",
        zh_hant: "{name} 沒有安裝 herdr",
    }
    NameHerdrStopped {
        en: "herdr isn’t running on {name}",
        zh_hant: "{name} 的 herdr 沒有執行",
    }
    NameHerdrFailed {
        en: "herdr isn’t responding on {name}",
        zh_hant: "{name} 的 herdr 沒有回應",
    }
    OfflineHelp {
        en: "Offline. Make sure the host is on, awake, and online.",
        zh_hant: "離線。請確認主機已開機、沒有睡眠，而且連得上網路。",
    }
    UnreachableHelp {
        en: "Can’t reach the host’s address. Make sure the host is on and awake, and that this computer is on a network that can reach it.",
        zh_hant: "連不到主機的位址。請確認主機已開機、沒有睡眠，而且這台電腦所在的網路連得到它。",
    }
    NotTrustedHelp {
        en: "This computer doesn’t trust the certificate that answered, so nothing was sent. If this network asks you to sign in, do that first.",
        zh_hant: "這台電腦不信任回應的憑證，所以沒有送出任何資料。如果目前的網路需要登入，請先登入。",
    }
    RelayUnreachableHelp {
        en: "Can’t reach the relay service. Check this computer’s network, or try another one.",
        zh_hant: "連不上中繼服務。請檢查這台電腦的網路，或換一個網路。",
    }
    RelayBusyHelp {
        en: "The relay service is busy. Wait a few minutes, then try again.",
        zh_hant: "中繼服務忙碌中。請等幾分鐘再試一次。",
    }
    TooManyDevicesHelp {
        en: "Too many devices are connected to this host. Close Purrdr on another device, then try again.",
        zh_hant: "連著這台主機的裝置太多了。請先在另一台裝置關掉 Purrdr，再試一次。",
    }
    HostBusyHelp {
        en: "The host is busy. Wait a minute, then try again.",
        zh_hant: "主機忙碌中。請等一分鐘再試一次。",
    }
    NotInstalledHelp {
        en: "The host service isn’t installed on the host any more. Install it again, and Purrdr will reconnect.",
        zh_hant: "主機上已經沒有主機服務。重新安裝後，Purrdr 會再連上。",
    }
    NotRunningHelp {
        en: "The host service isn’t running. On the host, run purrdr install --yes to start it.",
        zh_hant: "主機服務沒有在執行。請在主機執行 purrdr install --yes 啟動它。",
    }
    NoSshHelp {
        en: "The ssh program is missing from this computer. Install the OpenSSH client, then quit Purrdr and open it again.",
        zh_hant: "這台電腦找不到 ssh。請安裝 OpenSSH 用戶端，然後結束 Purrdr 再重新打開。",
    }
    SshUnreachableHelp {
        en: "Can’t reach the host with SSH. Check that the host is on and awake, and any computer you go through to get there.",
        zh_hant: "以 SSH 連不到主機。請確認主機已開機、沒有睡眠；中間要經過另一台電腦時，也請檢查那一台。",
    }
    SshNeedsPasswordHelp {
        en: "SSH couldn’t sign in without a password, and Purrdr doesn’t use passwords. If your key has a passphrase, unlock it with ssh-add, then try again.",
        zh_hant: "SSH 沒有密碼就登入不了，而 Purrdr 不使用密碼。如果金鑰有密語，請用 ssh-add 解鎖，再試一次。",
    }
    Usage {
        en: "Usage",
        zh_hant: "用量",
    }
    PlanUsage {
        en: "Plan Usage",
        zh_hant: "方案用量",
    }
    UsedOrLeft {
        en: "Show used or left",
        zh_hant: "顯示已用或剩餘",
    }
    UsageUsed {
        en: "Used",
        zh_hant: "已用",
    }
    UsageLeft {
        en: "Left",
        zh_hant: "剩餘",
    }
    OnePlanOnce {
        en: "A plan found on several hosts is shown once.",
        zh_hant: "同一個方案在多台主機讀到時只算一份。",
    }
    ShowFullEmail {
        en: "Show full email addresses",
        zh_hant: "顯示完整電子郵件",
    }
    EmailIsHidden {
        en: "Email hidden",
        zh_hant: "電子郵件已遮住",
    }
    ReadAt {
        en: "Updated {name}",
        zh_hant: "{name} 讀取",
    }
    ReadUsageAgain {
        en: "Read {name} usage again",
        zh_hant: "重新讀取 {name} 用量",
    }
    ReadingUsage {
        en: "Reading usage…",
        zh_hant: "正在讀取用量…",
    }
    FiveHours {
        en: "5 hours",
        zh_hant: "5 小時",
    }
    SevenDays {
        en: "7 days",
        zh_hant: "7 天",
    }
    OneMonth {
        en: "1 month",
        zh_hant: "1 個月",
    }
    GeminiModels {
        en: "Gemini models",
        zh_hant: "Gemini 模型",
    }
    OtherModels {
        en: "Other models",
        zh_hant: "其他模型",
    }
    ResetsAt {
        en: "Resets {name}",
        zh_hant: "{name} 重設",
    }
    AlreadyReset {
        en: "Already reset",
        zh_hant: "已經重設",
    }
    UsageNotUpdated {
        en: "That didn’t update. These are the last numbers.",
        zh_hant: "剛剛沒有更新成功，顯示的是上一次的結果。",
    }
    UsageTurnedOff {
        en: "The integration is off. These are the last numbers.",
        zh_hant: "整合已關閉，顯示的是上一次的結果。",
    }
    UsageFromLastTime {
        en: "Showing the usage read {name}.",
        zh_hant: "顯示 {name} 讀到的用量。",
    }
    UsageNotSignedIn {
        en: "{agent} on {name} isn’t signed in with a plan, so there is no plan usage to show.",
        zh_hant: "{name} 上的 {agent} 沒有用方案登入，所以沒有方案用量可以顯示。",
    }
    UsageNeedsIntegration {
        en: "Turn on {agent} in Agent Integration on {name} to see its usage.",
        zh_hant: "在 {name} 的 Agent 整合裡打開 {agent}，就能看到用量。",
    }
    GoToAgentIntegration {
        en: "Go to Agent Integration…",
        zh_hant: "前往 Agent 整合…",
    }
    NoUsageNumbers {
        en: "{name} has no usage numbers for {agent} right now. Use {agent} there, then read again.",
        zh_hant: "{name} 現在沒有 {agent} 的用量數字。在那裡用過 {agent} 之後再讀取。",
    }
    UsageNotRead {
        en: "{name} couldn’t read the usage of {agent}.",
        zh_hant: "{name} 讀不到 {agent} 的用量。",
    }
    UsageNeedsVersion {
        en: "To see usage, update the host service to {needed} or later first.",
        zh_hant: "要看用量，請先把主機服務更新到 {needed} 以上。",
    }
    UsageNeedsHostUpdate {
        en: "To see usage, update the host service first.",
        zh_hant: "要看用量，請先更新主機服務。",
    }
    NoUsageYet {
        en: "No Usage Yet",
        zh_hant: "還沒有用量",
    }
    NoUsageYetNext {
        en: "After Purrdr connects to a host, it reads the usage of Claude Code and Codex by itself.",
        zh_hant: "連上主機後，會自動讀取 Claude Code 與 Codex 的用量。",
    }
    TailscaleSignInNeeded {
        en: "Sign In to Tailscale First",
        zh_hant: "要先登入 Tailscale",
    }
    TailscaleSignInNeededNext {
        en: "A host on the way asks you to sign in to Tailscale. Try again, then sign in in your browser. Purrdr goes on by itself after that.",
        zh_hant: "連線途中的主機要你登入 Tailscale。請再試一次，並在瀏覽器登入，完成後 Purrdr 會自動繼續。",
    }
    SignInToTailscale {
        en: "Sign In to Tailscale",
        zh_hant: "登入 Tailscale",
    }
    TailscaleAsksToSignIn {
        en: "This host asks you to sign in to Tailscale again. Purrdr goes on by itself after you sign in.",
        zh_hant: "這台主機要求你重新登入 Tailscale。登入後 Purrdr 會自動繼續。",
    }
    MayBeAJumpHost {
        en: "If your SSH settings go through a jump host, the jump host may be the one asking. Sign in only if you trust these hosts.",
        zh_hant: "如果你的 SSH 設定會經過跳板機，要求登入的可能是跳板機。只有信任這些主機時才登入。",
    }
    SignInInBrowser {
        en: "Sign In in Browser",
        zh_hant: "在瀏覽器登入",
    }
    CopyLink {
        en: "Copy Link",
        zh_hant: "拷貝連結",
    }
    TailscaleSignInPage {
        en: "Tailscale sign-in page",
        zh_hant: "Tailscale 登入頁",
    }
    WaitingForTailscaleSignIn {
        en: "Waiting for Tailscale Sign-In",
        zh_hant: "等你登入 Tailscale",
    }
    ContinuesAfterBrowserSignIn {
        en: "This continues by itself after you finish in the browser.",
        zh_hant: "在瀏覽器完成登入後，這裡會自動繼續。",
    }
    OpenPageAgain {
        en: "Open Again",
        zh_hant: "再打開一次",
    }
    TailscaleSignInNotFinished {
        en: "Tailscale Sign-In Didn’t Finish",
        zh_hant: "沒有完成 Tailscale 登入",
    }
    TailscaleSignInNotFinishedNext {
        en: "The Tailscale sign-in wasn’t finished in time. Try again.",
        zh_hant: "沒有及時完成 Tailscale 登入，請再試一次。",
    }
    CannotReachOverTailscale {
        en: "Can’t Reach the Host over Tailscale",
        zh_hant: "連不到 Tailscale 上的主機",
    }
    CheckTailscaleIsOn {
        en: "Make sure Tailscale is on on this computer and the host is on. Then try again.",
        zh_hant: "請確認這台電腦已開啟 Tailscale，主機也開著，再試一次。",
    }
    TailscaleNotAllowed {
        en: "Tailscale Doesn’t Allow SSH to This Host",
        zh_hant: "Tailscale 不允許用 SSH 連到這台主機",
    }
    TailscaleNotAllowedNext {
        en: "Tailscale doesn’t let this account use SSH on this host. Check that you signed in with the right account and that your tailnet’s SSH access rules allow it. Then try again.",
        zh_hant: "Tailscale 不允許這個帳號用 SSH 連到這台主機。請檢查登入的帳號對不對，以及 tailnet 的 SSH 存取規則是否允許。然後再試一次。",
    }
    SshKeyRefusedHelp {
        en: "SSH couldn’t sign in with your keys. If your key has a passphrase, unlock it with ssh-add. When ssh signs in from a terminal, try again.",
        zh_hant: "SSH 用你的金鑰登入不了。如果金鑰有密語，請用 ssh-add 解鎖。在終端機用 ssh 登入得了之後，再試一次。",
    }
    SshHostKeyUnknownHelp {
        en: "The host’s fingerprint isn’t on record, so Purrdr didn’t sign in. Add this host with SSH again to check the fingerprint.",
        zh_hant: "沒有這台主機的指紋紀錄，所以 Purrdr 沒有登入。請以 SSH 再加入一次這台主機，比對指紋。",
    }
    SshHostKeyChangedHelp {
        en: "The host’s fingerprint has changed, so Purrdr didn’t sign in. Find out why. When ssh signs in from a terminal without a warning, add this host with SSH again.",
        zh_hant: "主機的指紋和之前不同，所以 Purrdr 沒有登入。請先查清楚原因。在終端機用 ssh 登入時不再出現警告之後，以 SSH 再加入一次這台主機。",
    }
    RemovedHelp {
        en: "The host removed this computer. To use it again, add the host again.",
        zh_hant: "主機已經移除這台電腦。要再使用的話，請再新增一次這台主機。",
    }
    TooOldHelp {
        en: "Purrdr on the host needs an update. On the host, run purrdr update, then try again.",
        zh_hant: "主機上的 Purrdr 需要更新。請在主機執行 purrdr update，再試一次。",
    }
    DifferentHostHelp {
        en: "A different host answered, so nothing was sent. If you reinstalled the host, remove it here, then add it again.",
        zh_hant: "回應的是另一台主機，所以沒有送出任何資料。如果你重裝過主機，請在這裡移除它，再新增一次。",
    }
    IdentityChangedHelp {
        en: "The host that answered isn’t the one Purrdr remembers, so Purrdr disconnected. If you reinstalled the host, remove it here, then add it again.",
        zh_hant: "回應的主機和記下的不是同一台，所以 Purrdr 中斷了連線。如果你重裝過主機，請在這裡移除它，再新增一次。",
    }
    HerdrMissingHelp {
        en: "Purrdr shows the agents that run in herdr. Install herdr on the host, and your chats will appear here.",
        zh_hant: "Purrdr 顯示在 herdr 裡執行的 Agent。請在主機安裝 herdr，聊天就會出現在這裡。",
    }
    HerdrStoppedHelp {
        en: "Open herdr on the host, and your chats will appear here.",
        zh_hant: "請在主機開啟 herdr，聊天就會出現在這裡。",
    }
    HerdrFailedHelp {
        en: "Restart herdr on the host, then try again.",
        zh_hant: "請在主機重新啟動 herdr，再試一次。",
    }
    UnknownTroubleHelp {
        en: "The connection failed and the reason isn’t known. Purrdr will keep trying.",
        zh_hant: "連線失敗，原因不明。Purrdr 會繼續試。",
    }
    NoHostsYet {
        en: "No hosts yet.",
        zh_hant: "還沒有主機。",
    }
    CredentialsUnreadable {
        en: "Can’t read the sign-in for this host. Unlock your system’s password storage and Purrdr will try again.",
        zh_hant: "讀不到這台主機的登入資料。請解鎖系統的密碼儲存區，Purrdr 會自動再試。",
    }
    CredentialsMissing {
        en: "The sign-in for this host is gone. Remove the host, then add it again.",
        zh_hant: "這台主機的登入資料不見了。請移除這台主機，再新增一次。",
    }
    RemovingHost {
        en: "Removing…",
        zh_hant: "正在移除…",
    }
    HostNotRemoved {
        en: "Couldn’t remove this host. Unlock your system’s password storage, then try again.",
        zh_hant: "沒有移除這台主機。請解鎖系統的密碼儲存區，再試一次。",
    }
    Rename {
        en: "Rename",
        zh_hant: "重新命名",
    }
    RenameHost {
        en: "Rename {name}",
        zh_hant: "重新命名 {name}",
    }
    Save {
        en: "Save",
        zh_hant: "儲存",
    }
    EditEllipsis {
        en: "Edit…",
        zh_hant: "編輯…",
    }
    EditHttps {
        en: "Edit HTTPS Connection",
        zh_hant: "編輯 HTTPS 連線",
    }
    EditSsh {
        en: "Edit SSH Connection",
        zh_hant: "編輯 SSH 連線",
    }
    EditRelay {
        en: "Edit Relay Connection",
        zh_hant: "編輯中繼連線",
    }
    AnotherRelayNeedsHost {
        en: "After you switch to another relay service, this host must be able to reach it too.",
        zh_hant: "換成另一個中繼服務後，這台主機也要能連到它。",
    }
    TestingRelay {
        en: "Testing the relay service…",
        zh_hant: "正在測試中繼服務…",
    }
    NotOnThatRelay {
        en: "This Host Isn’t on That Relay Yet",
        zh_hant: "這台主機還沒有使用那個中繼",
    }
    NotOnThatRelayNext {
        en: "Set up the relay on this host first, then try again.",
        zh_hant: "請先在這台主機設定那個中繼，再試一次。",
    }
    NowOnAnotherRelay {
        en: "This Host Uses a Different Relay",
        zh_hant: "這台主機使用的是另一個中繼",
    }
    NowOnAnotherRelayNext {
        en: "This connection now uses the relay the host is on. To use the relay you chose, set it up on this host first, then try again.",
        zh_hant: "這種連線方式已改用主機目前的中繼。要使用選取的中繼，請先在這台主機設定，再試一次。",
    }
    SetUpOnThisHost {
        en: "Set Up on This Host",
        zh_hant: "在這台主機設定",
    }
    ChooseRelayFirst {
        en: "Choose a relay service.",
        zh_hant: "請選擇中繼服務。",
    }
    ConnectFirstNext {
        en: "Connect to this host with HTTPS or SSH, then try again.",
        zh_hant: "請先用 HTTPS 或 SSH 連到這台主機，再試一次。",
    }
    OldRelayMayNotWorkNext {
        en: "Purrdr couldn’t save the new way in. This relay connection may not work until you save it again.",
        zh_hant: "Purrdr 還沒有存好新的登入資料。這種中繼連線可能不能用了，請再儲存一次。",
    }
    Port {
        en: "Port",
        zh_hant: "連接埠",
    }
    UserName {
        en: "User Name",
        zh_hant: "使用者名稱",
    }
    SignInWith {
        en: "Sign In With",
        zh_hant: "登入方式",
    }
    SshKey {
        en: "SSH Key",
        zh_hant: "SSH 金鑰",
    }
    WhenCodeIsNeeded {
        en: "You need a pairing code only for a new address or when the sign-in stopped working. Run {command} on the host to get one.",
        zh_hant: "只有換了位址或登入失效時才要填配對碼。在主機上執行 {command} 就能取得。",
    }
    SaveTestsFirst {
        en: "Save tests the connection first and only changes it if it works.",
        zh_hant: "按「儲存」會先測試，連得上才會更改。",
    }
    TestingNewAddress {
        en: "Testing the new address…",
        zh_hant: "正在測試新的位址…",
    }
    SaveAnyway {
        en: "Save Anyway",
        zh_hant: "仍然儲存",
    }
    SavedAnywaySsh {
        en: "If you save it anyway, Purrdr signs in there once it can be reached.",
        zh_hant: "仍然儲存的話，連得上之後 Purrdr 會自動登入。",
    }
    SavedAnywayHttps {
        en: "If you save it anyway, this connection stops working until you edit it again with a new pairing code.",
        zh_hant: "仍然儲存的話，要再編輯一次並填新的配對碼，才能用這種連線方式。",
    }
    NothingChanged {
        en: "Nothing was changed. {next}",
        zh_hant: "沒有更改。{next}",
    }
    CannotReachAddress {
        en: "Can’t Reach This Address",
        zh_hant: "連不上這個位址",
    }
    CheckAddress {
        en: "Check the address, then try again.",
        zh_hant: "請檢查位址，再試一次。",
    }
    GetNewCode {
        en: "Run {command} on the host to get a new pairing code, then try again.",
        zh_hant: "請在主機執行 {command}，取得新的配對碼，再試一次。",
    }
    CheckNetwork {
        en: "Another computer may be answering at that address, or this network asks you to sign in. Check both, then try again.",
        zh_hant: "在那個位址回應的可能是別台電腦，也可能是這個網路需要先登入。請檢查之後再試一次。",
    }
    RunThenTryAgain {
        en: "Run {command} on the host, then try again.",
        zh_hant: "請在主機執行 {command}，再試一次。",
    }
    MethodNotChanged {
        en: "The Connection Wasn’t Changed",
        zh_hant: "連線方式沒有更改",
    }
    TryOnceMore {
        en: "The reason isn’t known. Try again.",
        zh_hant: "原因不明，請再試一次。",
    }
    AnotherHostNext {
        en: "To use a different host, add it as a new host.",
        zh_hant: "要用別台主機，請另外加入主機。",
    }
    CannotTellSameHost {
        en: "Can’t Confirm It’s the Same Host",
        zh_hant: "沒辦法確認是同一台主機",
    }
    CannotTellSameHostNext {
        en: "Update Purrdr on the host, then try again. You can also remove this connection and add it again.",
        zh_hant: "請更新主機上的 Purrdr，再試一次。也可以移除這種連線方式，再重新加入。",
    }
    CheckSshFields {
        en: "Purrdr can’t use this. Check the address, port, and user name.",
        zh_hant: "這些內容不能用。請檢查位址、連接埠和使用者名稱。",
    }
    NeedsCode {
        en: "Enter a pairing code to use a new address or to sign in again.",
        zh_hant: "換了位址或要重新登入時，請填配對碼。",
    }
    AlreadyUsed {
        en: "This host already has a connection like this.",
        zh_hant: "這台主機已經有一樣的連線方式。",
    }
    OfferToTryOthers {
        en: "You now have more than one way to connect. If Purrdr can’t reach this host, should it try the others for you?",
        zh_hant: "你現在有不只一種連線方式。連不上這台主機時，要自動改用其他連線方式嗎？",
    }
    DoNotTryOthers {
        en: "Don’t Use",
        zh_hant: "不要",
    }
    TestConnection {
        en: "Test Connection",
        zh_hant: "測試連線",
    }
    TestingMethod {
        en: "Testing {method}",
        zh_hant: "正在測試 {method}",
    }
    TestAgainButton {
        en: "Test Again",
        zh_hant: "再測一次",
    }
    CopyResult {
        en: "Copy Result",
        zh_hant: "拷貝結果",
    }
    EverythingWorks {
        en: "Everything Works",
        zh_hant: "全部正常",
    }
    PartNetwork {
        en: "Connection to the host",
        zh_hant: "連到主機",
    }
    PartSignIn {
        en: "Signing in to the host",
        zh_hant: "登入主機",
    }
    PartHostLink {
        en: "Purrdr’s link to the host",
        zh_hant: "Purrdr 與主機的連線",
    }
    PartRelay {
        en: "Purrdr’s relay service",
        zh_hant: "Purrdr 的中繼服務",
    }
    PartHostOnRelay {
        en: "The host on the relay",
        zh_hant: "中繼上的主機",
    }
    PartHostPurrdr {
        en: "Purrdr on the host",
        zh_hant: "主機上的 Purrdr",
    }
    PartAgents {
        en: "Your coding agents",
        zh_hant: "你的 coding agent",
    }
    PartThisComputer {
        en: "This computer",
        zh_hant: "這台電腦",
    }
    PartWorks {
        en: "OK",
        zh_hant: "正常",
    }
    PartHasProblem {
        en: "Problem",
        zh_hant: "有問題",
    }
    PartIsTested {
        en: "Testing",
        zh_hant: "正在測試",
    }
    PartNotTested {
        en: "Not tested",
        zh_hant: "還沒測",
    }
    ConnectionTestReport {
        en: "Purrdr connection test",
        zh_hant: "Purrdr 連線測試",
    }
    TestedMethod {
        en: "Method: {method}",
        zh_hant: "方式：{method}",
    }
    HostDidNotAnswer {
        en: "The Host Didn’t Answer",
        zh_hant: "主機沒有回應",
    }
    HostNotOnline {
        en: "The Host Isn’t Online",
        zh_hant: "主機沒有上線",
    }
    HostRefusesSignIn {
        en: "The Host Didn’t Let You In",
        zh_hant: "主機不讓你登入",
    }
    PurrdrNotRunning {
        en: "Purrdr Isn’t Running on the Host",
        zh_hant: "主機上的 Purrdr 沒有執行",
    }
    PurrdrDoesNotAnswer {
        en: "Purrdr on the Host Isn’t Answering",
        zh_hant: "主機上的 Purrdr 沒有回應",
    }
    PurrdrTooOld {
        en: "Purrdr on the Host Is Out of Date",
        zh_hant: "主機上的 Purrdr 太舊了",
    }
    CannotConnect {
        en: "Can’t Connect to the Host",
        zh_hant: "連不上這台主機",
    }
    ConnectionDropped {
        en: "The Connection Dropped",
        zh_hant: "連線中斷了",
    }
    NotTheHostYouAdded {
        en: "This Host Doesn’t Look Like the One You Added",
        zh_hant: "這台主機看起來不是你加入的那一台",
    }
    HostCannotProveItself {
        en: "This Host Couldn’t Prove Who It Is",
        zh_hant: "這台主機沒辦法證明它的身分",
    }
    HostCertificateChanged {
        en: "The Host’s Certificate Has Changed",
        zh_hant: "主機的憑證和之前不同",
    }
    ComputerWasRemoved {
        en: "This Computer Was Removed from the Host",
        zh_hant: "這台電腦已經從主機移除",
    }
    NotSignedInHere {
        en: "This Computer Isn’t Signed In to the Host",
        zh_hant: "這台電腦還沒登入這台主機",
    }
    HostHasNoHerdr {
        en: "herdr Isn’t Installed on the Host",
        zh_hant: "主機沒有安裝 herdr",
    }
    HerdrIsNotRunning {
        en: "herdr Isn’t Running on the Host",
        zh_hant: "主機的 herdr 沒有執行",
    }
    HerdrDoesNotAnswer {
        en: "herdr Isn’t Responding on the Host",
        zh_hant: "主機的 herdr 沒有回應",
    }
    SeeWherePurrdrIs {
        en: "Run this on the host to see where Purrdr is, then enter it in this host’s settings.",
        zh_hant: "在主機上執行下面的指令，看 Purrdr 在哪個位址，再填進這台主機的設定。",
    }
    WakeThenRunToCheck {
        en: "Make sure the host is awake and connected to the internet. Then run this on the host:",
        zh_hant: "確認主機沒有睡眠，而且連得上網路。再到主機上執行：",
    }
    CheckAccountAndKey {
        en: "Check the account name and key, then try again.",
        zh_hant: "請檢查帳號名稱與金鑰，再試一次。",
    }
    CheckAddressAndNetwork {
        en: "Check the address and this computer’s network. If you use Tailscale, make sure it’s on.",
        zh_hant: "請確認位址，以及這台電腦所在的網路連得到它；有用 Tailscale 的話，確認它開著。",
    }
    OpenHerdrThenTest {
        en: "Open herdr on the host, then test again.",
        zh_hant: "在主機上開啟 herdr，再測一次。",
    }
    InstallHerdrThenTest {
        en: "Install herdr on the host, then test again.",
        zh_hant: "在主機上安裝 herdr，再測一次。",
    }
    RestartHerdrThenTest {
        en: "Restart herdr on the host, then test again.",
        zh_hant: "在主機上重新啟動 herdr，再測一次。",
    }
    RunOnTheHost {
        en: "Run this on the host:",
        zh_hant: "在主機上執行：",
    }
    RunAndFollow {
        en: "Run this on the host and follow what it says:",
        zh_hant: "在主機上執行，照它說的做：",
    }
    RunToCheck {
        en: "Run this on the host to check Purrdr:",
        zh_hant: "在主機上執行，檢查 Purrdr：",
    }
    RunToCheckTailscale {
        en: "Run this on the host to check that Tailscale is on:",
        zh_hant: "在主機上執行，確認 Tailscale 開著：",
    }
    KeepHostAwake {
        en: "Make sure the host is awake.",
        zh_hant: "確認主機沒有睡眠。",
    }
    SameNetworkAsHost {
        en: "Make sure this computer is on the same network as the host.",
        zh_hant: "確認這台電腦和主機在同一個網路。",
    }
    SetUpRouter {
        en: "Set up your router first so connections from outside can reach this host.",
        zh_hant: "請先設定路由器，讓外面連得進這台主機。",
    }
    TurnOnTailscale {
        en: "Turn on Tailscale on this computer.",
        zh_hant: "在這台電腦開啟 Tailscale。",
    }
    CheckInternet {
        en: "Check this computer’s internet connection.",
        zh_hant: "請檢查這台電腦的網路連線。",
    }
    TestAgain {
        en: "Test again.",
        zh_hant: "請再測一次。",
    }
    TestAgainLater {
        en: "Wait a moment, then test again.",
        zh_hant: "請等一下再測一次。",
    }
    UseAnotherMethod {
        en: "You can also use another connection for this host.",
        zh_hant: "也可以改用這台主機的其他連線方式。",
    }
    CloseAnotherDevice {
        en: "Close Purrdr on another device, then test again.",
        zh_hant: "請先在另一台裝置關掉 Purrdr，再測一次。",
    }
    CheckRightHost {
        en: "Check that you’re connecting to the right host, then test again.",
        zh_hant: "請確認連的是正確的主機，再測一次。",
    }
    CheckHostFirst {
        en: "If you didn’t change it, don’t connect. Check the host first.",
        zh_hant: "如果不是你改的，先不要連線，請先檢查主機。",
    }
    IfChangedOnPurpose {
        en: "If you changed this host on purpose, remove it and add it again.",
        zh_hant: "如果是你自己改的，請移除這台主機，再重新加入。",
    }
    EditWithNewCode {
        en: "Edit this connection and enter a new pairing code.",
        zh_hant: "請編輯這種連線方式，填新的配對碼。",
    }
    EditAndSaveToSignIn {
        en: "Edit this connection and choose Save to sign in again.",
        zh_hant: "請編輯這種連線方式，按「儲存」重新登入。",
    }
    AddToSignIn {
        en: "Add this connection again to sign in.",
        zh_hant: "請重新加入這種連線方式。",
    }
    UnlockStorage {
        en: "Unlock or turn on your system’s password storage, then test again.",
        zh_hant: "請解鎖或開啟系統的密碼儲存區，再測一次。",
    }
    RemoveEllipsis {
        en: "Remove…",
        zh_hant: "移除…",
    }
    RemoveHostEllipsis {
        en: "Remove {name}…",
        zh_hant: "移除 {name}…",
    }
    Remove {
        en: "Remove",
        zh_hant: "移除",
    }
    AskToRemove {
        en: "Remove {name}?",
        zh_hant: "要移除 {name} 嗎？",
    }
    WhatRemovingDoes {
        en: "This computer will no longer be able to connect to it. If the host is offline, it may still list this computer.",
        zh_hant: "這台電腦將不能再連上它。如果主機離線，主機的裝置清單可能還會留著這台電腦。",
    }
    YouStoppedTheAgent {
        en: "You stopped the agent",
        zh_hant: "你停止了 Agent",
    }
    StepNotRun {
        en: "You interrupted, so this step didn’t run",
        zh_hant: "你中斷了，這個步驟沒有執行",
    }
    NotUnderstood {
        en: "This version of Purrdr can’t show this part yet",
        zh_hant: "這個版本的 Purrdr 還不能顯示這段內容",
    }
    ImageCount {
        en: "Images: {count}",
        zh_hant: "圖片 {count} 張",
    }
    UsedSkill {
        en: "Skill: {name}",
        zh_hant: "使用技能：{name}",
    }
    ReportFrom {
        en: "Report from {name}",
        zh_hant: "{name} 的報告",
    }
    HandedOff {
        en: "Handed to another agent",
        zh_hant: "交給另一個 Agent",
    }
    Thinking {
        en: "Thinking",
        zh_hant: "思考",
    }
    BackgroundWork {
        en: "Background work",
        zh_hant: "背景工作",
    }
    StepResult {
        en: "Result",
        zh_hant: "結果",
    }
    CreatedFile {
        en: "Created a file",
        zh_hant: "建立檔案",
    }
    ChangedFile {
        en: "Changed a file",
        zh_hant: "修改檔案",
    }
    Image {
        en: "Image",
        zh_hant: "圖片",
    }
    AllowInChat {
        en: "Allow in This Chat",
        zh_hant: "這個聊天都允許",
    }
    AllowInProject {
        en: "Always Allow in This Project",
        zh_hant: "這個專案以後都允許",
    }
    AllowEverywhere {
        en: "Always Allow in Every Project",
        zh_hant: "所有專案以後都允許",
    }
    AllowAnythingInChat {
        en: "Allow Everything in This Chat",
        zh_hant: "這個聊天什麼都允許",
    }
    AllowAnythingInProject {
        en: "Always Allow Everything in This Project",
        zh_hant: "這個專案以後什麼都允許",
    }
    AllowAnythingEverywhere {
        en: "Always Allow Everything in Every Project",
        zh_hant: "所有專案以後什麼都允許",
    }
    InThisChat {
        en: "In this chat, ",
        zh_hant: "這個聊天裡，",
    }
    InThisProject {
        en: "In this project from now on, ",
        zh_hant: "這個專案以後，",
    }
    InEveryProject {
        en: "In every project from now on, ",
        zh_hant: "所有專案以後，",
    }
    ToolMayDo {
        en: "{name} won’t ask again for: ",
        zh_hant: "{name} 做這件事不再問你：",
    }
    ToolMayDoAnything {
        en: "{name} won’t ask again, whatever it does.",
        zh_hant: "{name} 不管做什麼都不再問你。",
    }
    MayEditFiles {
        en: "files can be changed without asking you.",
        zh_hant: "修改檔案不再問你。",
    }
    MayDoAnything {
        en: "the agent can do anything without asking you, even run commands and delete files.",
        zh_hant: "Agent 做任何事都不再問你，包括執行指令和刪除檔案。",
    }
    MayUseFolder {
        en: "the agent can use this folder: {name}",
        zh_hant: "Agent 可以使用這個資料夾：{name}",
    }
    NeedsApproval {
        en: "The agent needs your approval",
        zh_hant: "需要你核准",
    }
    HasQuestion {
        en: "The agent has a question for you",
        zh_hant: "Agent 有問題想問你",
    }
    NeedsYouHere {
        en: "The agent needs you",
        zh_hant: "Agent 需要你",
    }
    WantsToRun {
        en: "It wants to run this command:",
        zh_hant: "要執行這個指令：",
    }
    WantsToUseFile {
        en: "It wants to use {name} on this file:",
        zh_hant: "要對這個檔案使用 {name}：",
    }
    WantsToUseFiles {
        en: "It wants to use {name} on these files:",
        zh_hant: "要對這些檔案使用 {name}：",
    }
    WantsToOpenLink {
        en: "It wants to use {name} to open this link:",
        zh_hant: "要用 {name} 開啟這個網址：",
    }
    WantsToUse {
        en: "It wants to use {name}:",
        zh_hant: "要使用 {name}：",
    }
    InFolder {
        en: "Folder: {name}",
        zh_hant: "資料夾：{name}",
    }
    NoOtherDetails {
        en: "This action has no other details.",
        zh_hant: "這個動作沒有其他內容。",
    }
    ShortenedAction {
        en: "The host only sent part of this, so you can’t allow it here. See all of it in the terminal before you decide.",
        zh_hant: "主機只傳來一部分內容，所以不能在這裡允許。請到終端機看完整內容，再決定要不要允許。",
    }
    CollapsedLines {
        en: "The agent collapsed {count} lines, so they can’t be shown here.",
        zh_hant: "Agent 收合了 {count} 行，這裡看不到。",
    }
    CollapsedAction {
        en: "The agent collapsed part of this, so it can’t be shown here.",
        zh_hant: "Agent 收合了一部分內容，這裡看不到。",
    }
    OffscreenAction {
        en: "Part of this is outside the agent’s screen, so it can’t be shown here.",
        zh_hant: "有一部分在 Agent 的畫面外，這裡看不到。",
    }
    UnreadableAction {
        en: "The host couldn’t read what this request is for.",
        zh_hant: "主機讀不到這個要求的內容。",
    }
    UnrecognizedAction {
        en: "The host doesn’t recognize this kind of request, so it can’t tell whether everything is shown.",
        zh_hant: "主機不認得這種要求，無法確認內容是否完整。",
    }
    AgentDidNotSay {
        en: "The agent didn’t say what it wants to do, so you can’t allow it here.",
        zh_hant: "Agent 沒有說明要做什麼，所以不能在這裡允許。",
    }
    MayBeIncomplete {
        en: "This may be incomplete. Update the host service on {name} so the host can check. Run this command there:",
        zh_hant: "內容可能不完整。更新 {name} 的主機服務後，就能由主機確認。在主機上執行這個指令：",
    }
    AllowNotSent {
        en: "Allow wasn’t sent. The request just changed, and not all of it is shown.",
        zh_hant: "沒有送出「允許」。內容剛剛變了，而且沒有全部顯示。",
    }
    MoreNotShown {
        en: "There’s more that isn’t shown",
        zh_hant: "後面還有內容沒有顯示",
    }
    OnlyThePath {
        en: "Only the path is shown here. Check the contents on the host computer before you allow this.",
        zh_hant: "這裡只看得到路徑。允許前，請先到主機那台電腦上看內容。",
    }
    ScrollToSeeAll {
        en: "Scroll to see all of it.",
        zh_hant: "捲動可以看到全部內容。",
    }
    ActionHidLetters {
        en: "This has hidden characters, so you can’t see all of it here. To allow it, open the terminal.",
        zh_hant: "內容裡有看不見的字元，這裡看不到全部。要允許，請到終端機。",
    }
    HidLetters {
        en: "This has hidden characters that Purrdr took out. Check in the terminal before you answer.",
        zh_hant: "內容裡有看不見的字元，Purrdr 已經拿掉。請先到終端機看清楚再回答。",
    }
    AllowOnce {
        en: "Allow Once",
        zh_hant: "允許一次",
    }
    Deny {
        en: "Deny",
        zh_hant: "拒絕",
    }
    DenyWithNote {
        en: "Deny with Note…",
        zh_hant: "拒絕並說明…",
    }
    NoteHint {
        en: "What should the agent do instead?",
        zh_hant: "要 Agent 改怎麼做？",
    }
    DenyAndSend {
        en: "Deny and Send",
        zh_hant: "拒絕並送出",
    }
    TooLong {
        en: "This is too long. Use 2,000 characters or fewer.",
        zh_hant: "太長了，最多 2,000 個字。",
    }
    TheseAreRemembered {
        en: "These choices are remembered, so you won’t be asked again:",
        zh_hant: "下面的選擇會被記住，之後不再問你：",
    }
    IsRemembered {
        en: "{name}. This choice is remembered.",
        zh_hant: "{name}。這個選擇會被記住。",
    }
    BeCareful {
        en: "Be careful with this choice.",
        zh_hant: "選這個要小心。",
    }
    MoreChoicesInTerminal {
        en: "There are more choices in the terminal.",
        zh_hant: "終端機裡還有其他選擇。",
    }
    QuestionOf {
        en: "Question {name} of {count}",
        zh_hant: "第 {name} 題，共 {count} 題",
    }
    PickSeveral {
        en: "You can pick more than one.",
        zh_hant: "可以選好幾個。",
    }
    OwnAnswer {
        en: "Your own answer",
        zh_hant: "其他答案",
    }
    TypeAnswer {
        en: "Type your own answer",
        zh_hant: "自己輸入",
    }
    NextQuestion {
        en: "Next",
        zh_hant: "下一題",
    }
    PreviousQuestion {
        en: "Previous",
        zh_hant: "上一題",
    }
    SendAnswers {
        en: "Send Answers",
        zh_hant: "送出回答",
    }
    DiscussFirst {
        en: "Talk It Over First",
        zh_hant: "先討論",
    }
    SendingAnswer {
        en: "Sending your answer…",
        zh_hant: "正在送出你的回答…",
    }
    OnlyInTerminal {
        en: "This can only be answered in the terminal.",
        zh_hant: "這個只能在終端機回答。",
    }
    OpenTerminal {
        en: "Open Terminal",
        zh_hant: "打開終端機",
    }
    CanOnlyLook {
        en: "This computer can only look, so it can’t answer.",
        zh_hant: "這台電腦只能看，不能回答。",
    }
    CannotAnswerOffline {
        en: "You can answer once the host is connected again.",
        zh_hant: "連上主機之後就能回答。",
    }
    HerdrToAnswer {
        en: "You can answer once herdr is running on the host.",
        zh_hant: "主機上的 herdr 執行後，就能回答。",
    }
    UpdateToAnswer {
        en: "To answer here, update Purrdr on the host. Run this command there:",
        zh_hant: "要在這裡回答，請更新主機上的 Purrdr。在主機上執行這個指令：",
    }
    WaitingForNewScreen {
        en: "The screen changed, so your answer wasn’t sent. Waiting for the latest choices.",
        zh_hant: "畫面已經變了，剛才的回答沒有送出。正在等最新的選項。",
    }
    ScreenChanged {
        en: "The screen changed, so your answer wasn’t sent.",
        zh_hant: "畫面已經變了，剛才的回答沒有送出。",
    }
    AnsweredElsewhere {
        en: "This was already answered somewhere else.",
        zh_hant: "這個已經在別的地方回答了。",
    }
    NoteNotDelivered {
        en: "Your choice arrived, but your note didn’t.",
        zh_hant: "你的選擇已經送到，但說明文字沒有送到。",
    }
    AnswerTooLate {
        en: "The agent stopped waiting for an answer. Check in the terminal.",
        zh_hant: "等太久了，Agent 不再等這個回答。請到終端機看。",
    }
    RequestGone {
        en: "The agent no longer needs this answer.",
        zh_hant: "Agent 已經不需要這個回答了。",
    }
    AnswerUnconfirmed {
        en: "Purrdr can’t tell whether your answer arrived. Check in the terminal. It won’t be sent again.",
        zh_hant: "無法確認你的回答有沒有送到。請到終端機看，Purrdr 不會再送一次。",
    }
    AnswerNotSent {
        en: "Your answer wasn’t sent. You can try again.",
        zh_hant: "你的回答沒有送出去，可以再試一次。",
    }
    AnswerNotAccepted {
        en: "The host didn’t accept this answer. Change it and send it again.",
        zh_hant: "主機沒有接受這個回答。請修改後再送出。",
    }
    AnswerMaybeLost {
        en: "Your last answer may not have arrived, and the agent is still waiting. Please answer again.",
        zh_hant: "上次的回答可能沒有送到，Agent 還在等。請再回答一次。",
    }
    WaitingInTerminal {
        en: "The agent is waiting for you. Open the terminal to see what it needs.",
        zh_hant: "Agent 在等你。請打開終端機看它需要什麼。",
    }
    MoreWaiting {
        en: "{name} more waiting after this one",
        zh_hant: "後面還有 {name} 個在等你",
    }
    MessageTo {
        en: "Message {name}",
        zh_hant: "傳訊息給 {name}",
    }
    Send {
        en: "Send",
        zh_hant: "送出",
    }
    Stop {
        en: "Stop",
        zh_hant: "停止",
    }
    Hide {
        en: "Hide",
        zh_hant: "收起",
    }
    SendAgain {
        en: "Send Again",
        zh_hant: "再送一次",
    }
    SendAsNew {
        en: "Send as New Message",
        zh_hant: "當成新訊息傳送",
    }
    Sending {
        en: "Sending…",
        zh_hant: "傳送中…",
    }
    Delivered {
        en: "Delivered",
        zh_hant: "已送達",
    }
    MayHaveArrived {
        en: "This may or may not have arrived. Check the conversation, then decide.",
        zh_hant: "不確定有沒有送到。先看一下對話再決定。",
    }
    CannotTellIfArrived {
        en: "This may have arrived, but that can no longer be checked. Look at the conversation before sending it again.",
        zh_hant: "可能已經送到，但現在無法確認了。先看一下對話，再決定要不要重送。",
    }
    FilesAreGone {
        en: "The attachments weren’t kept. Put the message back, then add them again.",
        zh_hant: "附件沒有保留。請先放回輸入框，再重新加入附件。",
    }
    QueuedForReconnect {
        en: "Queued · Sends when reconnected",
        zh_hant: "排隊中 · 連上後送出",
    }
    QueuedNext {
        en: "Queued · Next",
        zh_hant: "排隊中 · 接著送出",
    }
    QueuedInMemory {
        en: "Queued · Lost when you quit Purrdr",
        zh_hant: "排隊中 · 結束 Purrdr 就會消失",
    }
    PutBackInMessageBox {
        en: "Put Back in Message Box",
        zh_hant: "放回輸入框",
    }
    DeleteMessage {
        en: "Delete",
        zh_hant: "刪除",
    }
    WaitedTooLong {
        en: "This message waited more than 10 minutes, so it wasn’t sent.",
        zh_hant: "這則訊息等了超過 10 分鐘，所以沒有送出。",
    }
    ConversationChanged {
        en: "The conversation changed, so this message wasn’t sent.",
        zh_hant: "對話已經變了，所以這則訊息沒有送出。",
    }
    ChatMayHaveChanged {
        en: "This chat may have new messages, so this one wasn’t sent. Check the chat, then send it again.",
        zh_hant: "聊天可能有新的內容，所以這則訊息沒有送出。請確認後再送。",
    }
    AgentAsksYou {
        en: "The agent is waiting for your answer, so this message wasn’t sent.",
        zh_hant: "Agent 正在等你回答，所以這則訊息沒有送出。",
    }
    AppDidNotAccept {
        en: "The app for this chat didn’t accept the message, so nothing was sent.",
        zh_hant: "這段聊天的 App 沒有接受訊息，所以沒有送出。",
    }
    AttachmentsWait {
        en: "The host is offline. Messages with attachments can’t be sent until it’s back. Remove them to queue the text.",
        zh_hant: "主機離線。有附件的訊息要等連上後才能送出；移除附件就能先排隊。",
    }
    AttachmentsCannotQueue {
        en: "Messages with Attachments Can’t Wait in Line",
        zh_hant: "有附件的訊息不能排隊",
    }
    SendWhenConnected {
        en: "Send it when you’re connected, or remove the attachment. Your message stays here.",
        zh_hant: "連上後再送，或移除附件。內容會留著。",
    }
    LineIsFull {
        en: "30 Messages Are Already Waiting for This Host",
        zh_hant: "這台主機已經有 30 則訊息在排隊",
    }
    CancelOneToQueue {
        en: "Cancel one, or wait until you’re connected. Your text stays in the message box.",
        zh_hant: "取消一則，或等連上後再送。內容會留在輸入框。",
    }
    OneUnsentMessage {
        en: "1 Message Hasn’t Been Sent",
        zh_hant: "有 1 則訊息還沒送出",
    }
    SomeUnsentMessages {
        en: "{count} Messages Haven’t Been Sent",
        zh_hant: "有 {count} 則訊息還沒送出",
    }
    UnsentAreLost {
        en: "Offline content is off, so these messages are lost if you quit now.",
        zh_hant: "離線內容已關閉，所以現在結束，這些訊息就會消失。",
    }
    UnsentCannotBeSaved {
        en: "Purrdr couldn’t save these messages to this computer, so they’re lost if you quit now.",
        zh_hant: "這些訊息無法存到這台電腦，所以現在結束就會消失。",
    }
    OneUnsentIsKept {
        en: "Your unsent message is kept.",
        zh_hant: "還沒送出的 1 則訊息會留著。",
    }
    SomeUnsentAreKept {
        en: "Your {count} unsent messages are kept.",
        zh_hant: "還沒送出的 {count} 則訊息會留著。",
    }
    QueuedOnlyInMemory {
        en: "Messages waiting to send are kept in memory only and are lost when you quit Purrdr.",
        zh_hant: "排隊的訊息只放在記憶體，結束 Purrdr 就會消失。",
    }
    OriginallyLine {
        en: "{path} (originally line {line})",
        zh_hant: "{path}（原本的第 {line} 行）",
    }
    EarlierNotSent {
        en: "Not sent, because the message before it didn’t go through.",
        zh_hant: "沒有送出，因為前一則沒有送成功。",
    }
    NotSentOffline {
        en: "Not sent. The host is offline.",
        zh_hant: "沒有送出，主機離線了。",
    }
    NotSentReadOnly {
        en: "Not sent. This computer can only watch.",
        zh_hant: "沒有送出。這台電腦只能看，不能操作。",
    }
    NotSentChatChanged {
        en: "Not sent. Something else is running in this chat now.",
        zh_hant: "沒有送出。這個聊天已經換成別的對話。",
    }
    NotSentNeedsAnswer {
        en: "Not sent. The agent is waiting for an answer, or something is already typed on the host. Check the terminal.",
        zh_hant: "沒有送出。Agent 在等你回答，或主機上還有沒送出的字。到終端機看看。",
    }
    NotSentBusy {
        en: "Not sent. Wait a moment, then try again.",
        zh_hant: "沒有送出。等一下再試。",
    }
    NotSentTooOld {
        en: "Not sent. Purrdr on the host needs an update.",
        zh_hant: "沒有送出。主機上的 Purrdr 需要更新。",
    }
    NotSentHerdr {
        en: "Not sent. Make sure herdr is running on the host.",
        zh_hant: "沒有送出。請確認主機上的 herdr 正在執行。",
    }
    NotSentUnknown {
        en: "Not sent. Try again.",
        zh_hant: "沒有送出，請再試一次。",
    }
    ChatClosed {
        en: "This chat was closed on the host.",
        zh_hant: "這個聊天已經在主機上關閉。",
    }
    UpdateToSend {
        en: "Update Purrdr on the host to send messages.",
        zh_hant: "更新主機上的 Purrdr 後，就能傳訊息。",
    }
    HerdrToSend {
        en: "You can send messages once herdr is running on the host.",
        zh_hant: "主機上的 herdr 執行後，就能傳訊息。",
    }
    OfflineMessagesWait {
        en: "Messages you send offline wait in line and go out when you reconnect. You can’t attach files or change the model offline.",
        zh_hant: "離線時送出的訊息會先排隊，連上後再送。離線時不能附加檔案或更改模型。",
    }
    Stopping {
        en: "Stopping…",
        zh_hant: "正在停止…",
    }
    Stopped {
        en: "Stopped.",
        zh_hant: "已停止。",
    }
    StoppedButOne {
        en: "Stopped, but 1 background task is still running.",
        zh_hant: "已停止，但背景還有 1 件工作在執行。",
    }
    StoppedButSome {
        en: "Stopped, but {count} background tasks are still running.",
        zh_hant: "已停止，但背景還有 {count} 件工作在執行。",
    }
    AskedToStop {
        en: "Asked it to stop. This may take a moment.",
        zh_hant: "已經請它停止，可能要等一下。",
    }
    NothingToStop {
        en: "Nothing was running.",
        zh_hant: "沒有正在執行的工作。",
    }
    OnlyBackgroundLeft {
        en: "Only background tasks are running. They can’t be stopped from here.",
        zh_hant: "只剩背景工作在執行，這裡停不了。",
    }
    WaitingNotStopped {
        en: "It’s waiting for your answer, so nothing was stopped.",
        zh_hant: "它在等你回答，沒有停止任何工作。",
    }
    DidNotStop {
        en: "It didn’t stop. Try again, or check the terminal.",
        zh_hant: "沒有停下來。再試一次，或到終端機看看。",
    }
    NotStoppedChatChanged {
        en: "Something else is running in this chat now, so nothing was stopped.",
        zh_hant: "這個聊天已經換成別的對話，沒有停止任何工作。",
    }
    UpdateToStop {
        en: "Update Purrdr on the host to stop it from here.",
        zh_hant: "更新主機上的 Purrdr 後，才能從這裡停止。",
    }
    MayHaveStopped {
        en: "It may or may not have stopped. Check the conversation.",
        zh_hant: "不確定有沒有停下來，先看一下對話。",
    }
    NewChat {
        en: "New Chat",
        zh_hant: "新增聊天",
    }
    OpensATab {
        en: "A new tab opens in this workspace.",
        zh_hant: "會在這個 Workspace 裡新增一個 Tab。",
    }
    FirstMessage {
        en: "First Message (Optional)",
        zh_hant: "第一則訊息（選填）",
    }
    FirstMessageNeeded {
        en: "First Message",
        zh_hant: "第一則訊息",
    }
    FirstMessageHint {
        en: "What should the agent do?",
        zh_hant: "要 Agent 做什麼？",
    }
    StartChat {
        en: "Start",
        zh_hant: "開始",
    }
    StartingChat {
        en: "Starting…",
        zh_hant: "正在開始…",
    }
    Loading {
        en: "Loading…",
        zh_hant: "正在讀取…",
    }
    NoneToChoose {
        en: "None",
        zh_hant: "沒有",
    }
    ShowLayout {
        en: "Show Layout",
        zh_hant: "顯示版面",
    }
    TerminalTabs {
        en: "Terminal-Only Tabs",
        zh_hant: "只有終端機的 Tab",
    }
    ChoosePane {
        en: "Choose a pane to open its chat or terminal",
        zh_hant: "選一個 Pane 打開它的聊天或終端機",
    }
    LoadingLayout {
        en: "Loading the layout…",
        zh_hant: "正在載入版面…",
    }
    LayoutUnreadable {
        en: "Can’t Load This Tab’s Layout",
        zh_hant: "無法讀取這個 Tab 的版面",
    }
    LayoutUnreadableTold {
        en: "The host didn’t answer. Make sure it’s on and online.",
        zh_hant: "主機沒有回應。請確認主機已開機，而且連得上網路。",
    }
    UpdateToShowLayout {
        en: "Update the Host Service to Show the Layout",
        zh_hant: "更新主機服務才能顯示版面",
    }
    PaneOf {
        en: "{number} of {count}",
        zh_hant: "第 {number} 個，共 {count} 個",
    }
    PaneWhole {
        en: "whole tab",
        zh_hant: "整個 Tab",
    }
    PaneLeft {
        en: "left",
        zh_hant: "左邊",
    }
    PaneRight {
        en: "right",
        zh_hant: "右邊",
    }
    PaneTop {
        en: "top",
        zh_hant: "上方",
    }
    PaneBottom {
        en: "bottom",
        zh_hant: "下方",
    }
    PaneTopLeft {
        en: "top left",
        zh_hant: "左上",
    }
    PaneTopRight {
        en: "top right",
        zh_hant: "右上",
    }
    PaneBottomLeft {
        en: "bottom left",
        zh_hant: "左下",
    }
    PaneBottomRight {
        en: "bottom right",
        zh_hant: "右下",
    }
    PaneMiddle {
        en: "middle",
        zh_hant: "中間",
    }
    RenameTabEllipsis {
        en: "Rename Tab…",
        zh_hant: "重新命名 Tab…",
    }
    CloseTabEllipsis {
        en: "Close Tab…",
        zh_hant: "關閉 Tab…",
    }
    TabsOnlyWatched {
        en: "This Computer Can Only Watch",
        zh_hant: "這台電腦只能看，不能操作",
    }
    UpdateToChangeTabs {
        en: "Update the Host Service to Change Tabs",
        zh_hant: "更新主機服務後才能更改 Tab",
    }
    HerdrToChangeTabs {
        en: "Start herdr on the Host to Change Tabs",
        zh_hant: "主機上的 herdr 執行後才能更改 Tab",
    }
    ReconnectToChangeTabs {
        en: "Reconnect to the Host to Change Tabs",
        zh_hant: "重新連線後才能更改 Tab",
    }
    TerminalTabsStay {
        en: "Rename or Close Terminal-Only Tabs on the Host",
        zh_hant: "只有終端機的 Tab 要在主機上改名或關閉",
    }
    CannotChangeTabs {
        en: "This Tab Can’t Be Changed Now",
        zh_hant: "目前不能更改這個 Tab",
    }
    RenameTab {
        en: "Rename Tab",
        zh_hant: "重新命名 Tab",
    }
    RenameTabTold {
        en: "The tab in “{workspace}”. herdr on the host will be renamed too.",
        zh_hant: "「{workspace}」裡的 Tab。主機上的 herdr 也會一起改。",
    }
    TabName {
        en: "Tab Name",
        zh_hant: "Tab 名稱",
    }
    CloseTab {
        en: "Close Tab",
        zh_hant: "關閉 Tab",
    }
    CloseTabAndWorkspace {
        en: "Close Tab and Workspace",
        zh_hant: "關閉 Tab 與 Workspace",
    }
    CloseThisTab {
        en: "Close Tab “{name}”?",
        zh_hant: "要關閉 Tab「{name}」嗎？",
    }
    AgentIsWorking {
        en: "{agent} is working.",
        zh_hant: "{agent} 正在工作。",
    }
    AgentsAreWorking {
        en: "{count} agents are working.",
        zh_hant: "{count} 個 Agent 正在工作。",
    }
    AgentIsWaiting {
        en: "{agent} is waiting for you.",
        zh_hant: "{agent} 在等你回覆。",
    }
    AgentsAreWaiting {
        en: "{count} agents are waiting for you.",
        zh_hant: "{count} 個 Agent 在等你回覆。",
    }
    NoAgentIsWorking {
        en: "No agent is working.",
        zh_hant: "沒有 Agent 在工作。",
    }
    OnePane {
        en: "1 pane",
        zh_hant: "1 個 Pane",
    }
    ManyPanes {
        en: "{count} panes",
        zh_hant: "{count} 個 Pane",
    }
    TabStops {
        en: "This tab has {panes}. Everything running in it will stop, including its agents.",
        zh_hant: "這個 Tab 有 {panes}，裡面執行的所有東西都會停止，包括 Agent。",
    }
    TabIsTheLast {
        en: "This tab has {panes}. It’s the last tab in “{workspace}”, so the workspace closes too.",
        zh_hant: "這個 Tab 有 {panes}，也是「{workspace}」的最後一個 Tab，所以 Workspace 會一併關閉。",
    }
    TabIsAlsoTheLast {
        en: "It’s also the last tab in “{workspace}”, so the workspace closes too.",
        zh_hant: "這也是「{workspace}」的最後一個 Tab，所以 Workspace 會一併關閉。",
    }
    HistoryStays {
        en: "Chat history stays on the host.",
        zh_hant: "對話紀錄會留在主機上。",
    }
    TabMayHaveClosed {
        en: "The Tab May or May Not Have Closed",
        zh_hant: "不確定 Tab 有沒有關閉",
    }
    TabMayHaveClosedTold {
        en: "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. After the list updates, check whether the tab is still there, then decide.",
        zh_hant: "沒有收到主機的回覆，不確定有沒有完成。Purrdr 不會再送一次。列表更新後，請先看 Tab 還在不在，再決定。",
    }
    TabNotClosed {
        en: "The Tab Wasn’t Closed",
        zh_hant: "Tab 沒有關閉",
    }
    TabMayBeRenamed {
        en: "The host didn’t reply, so the tab may already have the new name. Check the list before you try again.",
        zh_hant: "沒有收到主機的回覆，Tab 可能已經改名。請先看列表，再決定要不要重試。",
    }
    TabGone {
        en: "This tab was closed on the host.",
        zh_hant: "這個 Tab 已經在主機上關閉。",
    }
    TabNameNotAllowed {
        en: "The host doesn’t accept this name. Try a shorter one.",
        zh_hant: "主機不接受這個名稱，請改短一點。",
    }
    TabOffline {
        en: "The host is offline. Try again after it reconnects.",
        zh_hant: "主機離線。重新連線後再試一次。",
    }
    TabReadOnly {
        en: "This computer can only watch this host.",
        zh_hant: "這台電腦在這部主機只能看。",
    }
    TabHostTooOld {
        en: "Update the host service on this host first.",
        zh_hant: "請先更新這部主機上的主機服務。",
    }
    TabHerdr {
        en: "herdr isn’t running on the host.",
        zh_hant: "主機上的 herdr 沒有執行。",
    }
    OneTab {
        en: "1 tab",
        zh_hant: "1 個 Tab",
    }
    ManyTabs {
        en: "{count} tabs",
        zh_hant: "{count} 個 Tab",
    }
    WorkspaceNamed {
        en: "Workspace “{workspace}”",
        zh_hant: "Workspace「{workspace}」",
    }
    RenameWorkspaceEllipsis {
        en: "Rename Workspace…",
        zh_hant: "重新命名 Workspace…",
    }
    CloseWorkspaceEllipsis {
        en: "Close Workspace…",
        zh_hant: "關閉 Workspace…",
    }
    UpdateToManageWorkspaces {
        en: "Update the Host Service to Manage Workspaces",
        zh_hant: "更新主機服務，才能管理 Workspace",
    }
    HerdrToManageWorkspaces {
        en: "Start herdr on the Host to Manage Workspaces",
        zh_hant: "主機上的 herdr 執行後，才能管理 Workspace",
    }
    ReconnectToManageWorkspaces {
        en: "Reconnect to the Host to Manage Workspaces",
        zh_hant: "重新連線後，才能管理 Workspace",
    }
    CannotChangeWorkspace {
        en: "This Workspace Can’t Be Changed Now",
        zh_hant: "目前不能更改這個 Workspace",
    }
    RenameWorkspace {
        en: "Rename Workspace",
        zh_hant: "重新命名 Workspace",
    }
    RenameWorkspaceTold {
        en: "This names the whole workspace. Its {count} tabs keep their names. herdr on the host will be renamed too.",
        zh_hant: "這是整個 Workspace 的名稱，裡面的 {count} 個 Tab 不會改名。主機上的 herdr 也會一起改。",
    }
    RenameWorkspaceOfOneTab {
        en: "This names the whole workspace. Its tab keeps its name. herdr on the host will be renamed too.",
        zh_hant: "這是整個 Workspace 的名稱，裡面的 Tab 不會改名。主機上的 herdr 也會一起改。",
    }
    WorkspaceName {
        en: "Workspace Name",
        zh_hant: "Workspace 名稱",
    }
    WorkspaceMayBeRenamed {
        en: "The host didn’t reply, so the workspace may already have the new name. Check its name in the menu before you try again.",
        zh_hant: "沒有收到主機的回覆，Workspace 可能已經改名。請先看選單上的名稱，再決定要不要重試。",
    }
    WorkspaceGone {
        en: "This workspace was closed on the host.",
        zh_hant: "這個 Workspace 已經在主機上關閉。",
    }
    CloseWorkspace {
        en: "Close Workspace",
        zh_hant: "關閉 Workspace",
    }
    CloseThisWorkspace {
        en: "Close Workspace “{name}”?",
        zh_hant: "要關閉 Workspace「{name}」嗎？",
    }
    WorkspaceStops {
        en: "It has {tabs} and {panes}. Everything running in this workspace will stop, including its agents. Chat history stays on the host.",
        zh_hant: "裡面有 {tabs}、{panes}。執行中的一切都會停止，包含 Agent。聊天紀錄仍留在主機上。",
    }
    QuietWorkspaceStops {
        en: "It has {tabs} and {panes}, and no agent is working. Everything running in it will stop. Chat history stays on the host.",
        zh_hant: "裡面有 {tabs}、{panes}，沒有 Agent 在工作。執行中的一切都會停止。聊天紀錄仍留在主機上。",
    }
    ChangedWorkspaceStops {
        en: "Something just changed, so check again. It now has {tabs} and {panes}. Everything running in it will stop.",
        zh_hant: "剛剛有變動，請再確認一次。裡面現在有 {tabs}、{panes}，執行中的一切都會停止。",
    }
    AgentsAtWork {
        en: "Agents at work",
        zh_hant: "正在工作的 Agent",
    }
    WorkspaceMayHaveClosed {
        en: "The Workspace May or May Not Have Closed",
        zh_hant: "不確定 Workspace 有沒有關閉",
    }
    WorkspaceMayHaveClosedTold {
        en: "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. After the list updates, check whether its chats are still there, then decide.",
        zh_hant: "沒有收到主機的回覆，不確定有沒有完成。Purrdr 不會再送一次。列表更新後，請先看裡面的聊天還在不在，再決定。",
    }
    WorkspaceNotClosed {
        en: "Couldn’t Close Workspace “{name}”",
        zh_hant: "無法關閉 Workspace「{name}」",
    }
    WorktreesOpen {
        en: "This repo’s worktree workspaces are still open. Close them first.",
        zh_hant: "這個 repo 的 worktree Workspace 還開著，請先關閉它們。",
    }
    TheseWorktreesOpen {
        en: "This repo’s worktree workspaces are still open. Close them first: {names}.",
        zh_hant: "這個 repo 的 worktree Workspace 還開著，請先關閉：{names}。",
    }
    ClosedWorkspace {
        en: "Closed Workspace “{name}”",
        zh_hant: "已關閉 Workspace「{name}」",
    }
    ChooseOnTheLeft {
        en: "Choose a chat on the left.",
        zh_hant: "從左側選一個聊天。",
    }
    AgentDidNotStop {
        en: "{name} Didn’t Stop",
        zh_hant: "{name} 沒有停下來",
    }
    StopWasSent {
        en: "Stop was sent, but the agent didn’t stop.",
        zh_hant: "已送出停止，但 Agent 沒有停下來。",
    }
    ForceQuitEllipsis {
        en: "Force Quit…",
        zh_hant: "強制結束…",
    }
    ForceQuit {
        en: "Force Quit",
        zh_hant: "強制結束",
    }
    ForceQuitAgent {
        en: "Force Quit {name}?",
        zh_hant: "要強制結束 {name} 嗎？",
    }
    ForceQuitAgentTold {
        en: "The agent’s process may end right away, and work in progress won’t be saved. Chat history stays on the host.",
        zh_hant: "Agent 的程序可能會直接結束，正在做的工作不會存下來。對話紀錄會留在主機上。",
    }
    ForceQuitting {
        en: "Force quitting {name}…",
        zh_hant: "正在強制結束 {name}…",
    }
    AgentHasQuit {
        en: "{name} Has Quit",
        zh_hant: "{name} 已經結束",
    }
    StartAgainInTerminal {
        en: "The tab is still open. You can start again in the terminal.",
        zh_hant: "Tab 還在，可以在終端機重新開始。",
    }
    ItsTabClosedToo {
        en: "Its tab closed too.",
        zh_hant: "它的 Tab 也關閉了。",
    }
    CouldNotForceQuit {
        en: "Couldn’t Force Quit",
        zh_hant: "沒有強制結束",
    }
    StillRunningUseTerminal {
        en: "{name} is still running. Use the terminal instead.",
        zh_hant: "{name} 還在執行。請在終端機處理。",
    }
    MayHaveQuit {
        en: "Couldn’t Confirm It Quit",
        zh_hant: "無法確認是否已經結束",
    }
    MayHaveQuitTold {
        en: "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. The real status shows after it reconnects.",
        zh_hant: "沒有收到主機的回覆，不確定有沒有完成。Purrdr 不會再送一次。重新連上後會顯示實際的狀態。",
    }
    ForceQuitNotSent {
        en: "Force Quit Wasn’t Sent",
        zh_hant: "沒有強制結束",
    }
    StoppedForYourAnswer {
        en: "{name} has stopped and is waiting for your answer.",
        zh_hant: "{name} 已經停下來，正在等你回答。",
    }
    HadAlreadyStopped {
        en: "{name} has already stopped.",
        zh_hant: "{name} 已經停下來了。",
    }
    AnotherConversationNow {
        en: "This chat now has a different conversation.",
        zh_hant: "這個聊天已經換成別的對話。",
    }
    CannotForceQuitReadOnly {
        en: "This computer can only watch {host}, so it can’t force quit.",
        zh_hant: "這台電腦在 {host} 只能看，不能強制結束。",
    }
    UpdateToForceQuit {
        en: "Update the host service to force quit from here.",
        zh_hant: "更新主機服務後，才能從這裡強制結束。",
    }
    UpdateHostService {
        en: "Update Host Service…",
        zh_hant: "更新主機服務…",
    }
    CloseNotice {
        en: "Close",
        zh_hant: "關閉",
    }
    AboutThisNote {
        en: "About this note: {note}",
        zh_hant: "想討論這則註記：{note}",
    }
    YouShouldKnow {
        en: "You should know",
        zh_hant: "You should know",
    }
    LearnMore {
        en: "Learn More",
        zh_hant: "深入了解",
    }
    KnewThat {
        en: "I Knew That",
        zh_hant: "早就知道",
    }
    NoteGotIt {
        en: "Got It",
        zh_hant: "了解",
    }
    DiscussInChat {
        en: "Discuss in Chat",
        zh_hant: "在聊天中討論",
    }
    DismissNote {
        en: "Dismiss note",
        zh_hant: "關閉註記",
    }
    ShowWholeNote {
        en: "Show the whole note: {note}",
        zh_hant: "顯示整則註記：{note}",
    }
    NoteChanged {
        en: "This note changed on the host. Showing the latest one.",
        zh_hant: "主機上的這則註記已經變了，改為顯示最新的。",
    }
    NoteMayBeUpdated {
        en: "The host didn’t reply, so Purrdr can’t tell whether the note was updated. Purrdr won’t send it again. The real status shows after it reconnects.",
        zh_hant: "沒有收到主機的回覆，不確定註記有沒有更新。Purrdr 不會再送一次。重新連上後會顯示實際的狀態。",
    }
    NoteUpdatedMeanwhile {
        en: "Claude Code was updating the notes at the same time. Nothing was changed; try again.",
        zh_hant: "Claude Code 剛好同時在更新註記，所以沒有做任何變更。請再試一次。",
    }
    NoteNotUpdated {
        en: "Couldn’t update the note. Nothing was changed; try again.",
        zh_hant: "無法更新註記，沒有做任何變更。請再試一次。",
    }
    UpdateNotesHere {
        en: "Update Notes on This Host?",
        zh_hant: "要更新這台主機上的註記嗎？",
    }
    UpdateNotesHereTold {
        en: "To mark notes, Purrdr updates Claude Code’s notes on this host. You can undo Purrdr’s changes in Settings.",
        zh_hant: "為了標記註記，Purrdr 會更新這台主機上 Claude Code 的註記。可以在設定中復原 Purrdr 的變更。",
    }
    AllowNotes {
        en: "Allow",
        zh_hant: "允許",
    }
    ClaudeNotes {
        en: "Claude Code Notes",
        zh_hant: "Claude Code 的註記",
    }
    ClaudeNotesTold {
        en: "Purrdr has updated the notes on this host.",
        zh_hant: "Purrdr 更新過這台主機上的註記。",
    }
    UndoChanges {
        en: "Undo Changes…",
        zh_hant: "復原變更…",
    }
    UndoNoteChanges {
        en: "Undo Purrdr’s Changes to Notes?",
        zh_hant: "要復原 Purrdr 對註記的變更嗎？",
    }
    UndoNoteChangesTold {
        en: "Notes you marked may appear again. Purrdr will ask before it updates notes on this host again.",
        zh_hant: "標記過的註記可能會再出現。下次要更新這台主機上的註記時，Purrdr 會再問一次。",
    }
    UndoingChanges {
        en: "Undoing changes…",
        zh_hant: "正在復原變更…",
    }
    NotesNotUndone {
        en: "Couldn’t undo Purrdr’s changes. Try again.",
        zh_hant: "無法復原 Purrdr 的變更。請再試一次。",
    }
    NotesMayBeUndone {
        en: "The host didn’t reply, so Purrdr can’t tell whether its changes were undone. You can undo them again.",
        zh_hant: "沒有收到主機的回覆，不確定有沒有復原。可以再復原一次。",
    }
    NewWorktreeEllipsis {
        en: "New Worktree…",
        zh_hant: "新增 Worktree…",
    }
    NewWorktree {
        en: "New Worktree",
        zh_hant: "新增 Worktree",
    }
    NotInGit {
        en: "“{name}” Isn’t a Git Project",
        zh_hant: "「{name}」不是 Git 專案",
    }
    NewWorktreeTold {
        en: "Makes a new branch from “{name}” and opens it as its own workspace, so its files aren’t shared with other chats in the project.",
        zh_hant: "從「{name}」建立新分支，並開成獨立的 Workspace。檔案不會和同一個專案的其他聊天共用。",
    }
    NewBranchName {
        en: "New Branch Name",
        zh_hant: "新分支的名稱",
    }
    BranchMayExist {
        en: "If the branch already exists, it’s used as is.",
        zh_hant: "分支已經存在時，會直接使用它。",
    }
    CreateWorktree {
        en: "Create",
        zh_hant: "新增",
    }
    CreatingWorktree {
        en: "Creating…",
        zh_hant: "正在新增…",
    }
    WorktreeNotCreated {
        en: "The Worktree Wasn’t Created",
        zh_hant: "沒有新增 worktree",
    }
    HostGaveReason {
        en: "The host gave this reason:",
        zh_hant: "主機回報的原因：",
    }
    GitRefusedWorktree {
        en: "Git on the host refused and didn’t say why. Try another branch name.",
        zh_hant: "主機上的 Git 沒有完成，也沒有說原因。請換一個分支名稱再試。",
    }
    WorktreeNeedsGit {
        en: "“{name}” isn’t a Git project, so it can’t have worktrees.",
        zh_hant: "「{name}」不是 Git 專案，不能新增 worktree。",
    }
    GitNotOnHost {
        en: "Git isn’t installed on this host. Install it there, then try again.",
        zh_hant: "這台主機沒有安裝 Git。請先在主機上安裝，再試一次。",
    }
    BranchNotAllowed {
        en: "This name can’t be used for a branch. Use a shorter one without spaces or special characters.",
        zh_hant: "這個名稱不能當分支名稱。請改短一點，不要有空白或特殊符號。",
    }
    WorktreeWorkspaceGone {
        en: "That workspace was closed.",
        zh_hant: "那個 Workspace 已經關閉。",
    }
    WorktreeMayExist {
        en: "The Worktree May or May Not Have Been Created",
        zh_hant: "不確定有沒有新增 worktree",
    }
    WorktreeMayExistTold {
        en: "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. First look for it in the Workspace list in New Chat.",
        zh_hant: "沒有收到主機的回覆，不確定有沒有完成。Purrdr 不會再送一次。請先在新增聊天的 Workspace 清單看它在不在。",
    }
    JustCreatedWorktree {
        en: "The worktree you just created.",
        zh_hant: "剛新增的 worktree。",
    }
    TabUnknown {
        en: "The host couldn’t do this. Try again.",
        zh_hant: "主機沒有完成。請再試一次。",
    }
    OnlyWatching {
        en: "Can only watch",
        zh_hant: "只能看",
    }
    NeedsUpdate {
        en: "Needs an update",
        zh_hant: "需要更新",
    }
    HerdrNotReady {
        en: "herdr isn’t running",
        zh_hant: "herdr 沒有執行",
    }
    Offline {
        en: "Offline",
        zh_hant: "離線",
    }
    NewChatOnlyWatching {
        en: "This Computer Can Only Watch {name}",
        zh_hant: "這台電腦在 {name} 只能看，不能新增聊天",
    }
    PairAgainToStart {
        en: "To start chats, pair again on {name} without choosing read-only, or choose another host.",
        zh_hant: "要改成可以操作，請在 {name} 重新配對，不要選唯讀；或改選別台主機。",
    }
    UpdateToStartChat {
        en: "Update the Host Service to Start Chats from Here",
        zh_hant: "更新主機服務後，才能從這裡新增聊天",
    }
    RunToUpdate {
        en: "Run this command on {name}. You can start chats when the update finishes:",
        zh_hant: "在 {name} 執行這個指令，更新完成後就能使用：",
    }
    NewChatOffline {
        en: "You can start a chat when the host is back online, or choose another host.",
        zh_hant: "主機恢復連線後就能新增聊天，也可以改選別台主機。",
    }
    HerdrNotAnswering {
        en: "herdr Isn’t Responding on {name}",
        zh_hant: "{name} 的 herdr 沒有回應",
    }
    NewChatHerdr {
        en: "Make sure herdr is installed and open on the host. You can then start a chat.",
        zh_hant: "請確認主機已安裝並開啟 herdr，之後就能新增聊天。",
    }
    NewChatNoTool {
        en: "Get one tool working on the host first. You can then start a chat.",
        zh_hant: "請先讓主機上的一個工具能用，之後就能新增聊天。",
    }
    NewChatUnreadable {
        en: "Couldn’t Load Agents and Workspaces",
        zh_hant: "沒有讀到 Agent 和 Workspace",
    }
    NewChatUnreadableTold {
        en: "{name} didn’t answer. Your message is kept.",
        zh_hant: "{name} 沒有回應。你寫的內容還在。",
    }
    NoAgents {
        en: "No Agents on {name}",
        zh_hant: "{name} 沒有可以用的 Agent",
    }
    NoAgentsTold {
        en: "Install an agent on the host, such as Claude Code, then try again. You can also open a tab with only a terminal.",
        zh_hant: "請先在主機安裝 Agent，例如 Claude Code，再試一次。也可以開只有終端機的 Tab。",
    }
    NoWorkspaces {
        en: "No Workspaces on {name}",
        zh_hant: "{name} 還沒有 Workspace",
    }
    NoWorkspacesTold {
        en: "Choose a folder to open one in.",
        zh_hant: "選一個資料夾，在那裡開新的 Workspace。",
    }
    ChooseAnotherFolder {
        en: "Choose Another Folder…",
        zh_hant: "選擇其他資料夾…",
    }
    ChooseFolder {
        en: "Choose Folder",
        zh_hant: "選擇資料夾",
    }
    FolderAbove {
        en: "Up",
        zh_hant: "上一層",
    }
    HomeFolder {
        en: "Home",
        zh_hant: "家目錄",
    }
    OpensAWorkspace {
        en: "A new workspace opens in this folder.",
        zh_hant: "會在這個資料夾開一個新的 Workspace。",
    }
    OpensAWorkspaceThere {
        en: "A new workspace opens in the folder you choose.",
        zh_hant: "會在選好的資料夾開一個新的 Workspace。",
    }
    UseThisFolder {
        en: "Use This Folder",
        zh_hant: "使用這個資料夾",
    }
    CannotOpenFolder {
        en: "Can’t Open This Folder",
        zh_hant: "無法打開這個資料夾",
    }
    FolderGone {
        en: "This folder isn’t on {host}.",
        zh_hant: "{host} 上沒有這個資料夾。",
    }
    FolderNotAllowed {
        en: "{host} doesn’t show this folder to other devices.",
        zh_hant: "{host} 不讓其他裝置看這個資料夾。",
    }
    FolderUnreadable {
        en: "You don’t have permission to open it on {host}.",
        zh_hant: "你在 {host} 上沒有權限打開。",
    }
    FolderTooOld {
        en: "Update Purrdr on {host} to choose a folder.",
        zh_hant: "更新 {host} 上的 Purrdr 後，才能選資料夾。",
    }
    FolderOffline {
        en: "{host} is offline. Try again when it’s back online.",
        zh_hant: "{host} 離線了。恢復連線後再試一次。",
    }
    FolderUnknown {
        en: "{host} didn’t answer. Try again.",
        zh_hant: "{host} 沒有回應。請再試一次。",
    }
    NoFoldersInside {
        en: "No Folders Inside",
        zh_hant: "裡面沒有資料夾",
    }
    OnlyFirstFolders {
        en: "There are too many folders to show them all.",
        zh_hant: "資料夾太多，只顯示前面一部分。",
    }
    Model {
        en: "Model",
        zh_hant: "模型",
    }
    ReasoningEffort {
        en: "Reasoning Effort",
        zh_hant: "推理強度",
    }
    PermissionMode {
        en: "Permission Mode",
        zh_hant: "權限模式",
    }
    HostChooses {
        en: "Default",
        zh_hant: "預設",
    }
    HostChoosesNamed {
        en: "Default ({name})",
        zh_hant: "預設（{name}）",
    }
    HostSetting {
        en: "Uses the setting on {name}.",
        zh_hant: "使用 {name} 上的設定。",
    }
    HostDefault {
        en: "Host default",
        zh_hant: "主機的預設值",
    }
    CannotReadChoices {
        en: "Can’t read what this host offers. Trying again shortly.",
        zh_hant: "讀不到主機提供的選項，稍後會再試。",
    }
    EffortMayBeIgnored {
        en: "Your host may override the reasoning effort.",
        zh_hant: "你的主機可能會改用它自己設定的推理強度。",
    }
    UpdateToChoose {
        en: "Update the host service to choose one here.",
        zh_hant: "更新主機服務後，才能在這裡選。",
    }
    EffortLow {
        en: "Low",
        zh_hant: "低",
    }
    EffortMedium {
        en: "Medium",
        zh_hant: "中",
    }
    EffortHigh {
        en: "High",
        zh_hant: "高",
    }
    EffortExtraHigh {
        en: "Extra High",
        zh_hant: "特高",
    }
    EffortMax {
        en: "Max",
        zh_hant: "最高",
    }
    ModeNormal {
        en: "Normal",
        zh_hant: "一般",
    }
    ModeNormalTold {
        en: "Asks before it edits files or runs commands.",
        zh_hant: "修改檔案、執行指令前都會問你。",
    }
    ModeAcceptEdits {
        en: "Accept Edits",
        zh_hant: "接受編輯",
    }
    ModeAcceptEditsTold {
        en: "Edits files without asking. Still asks before commands.",
        zh_hant: "直接修改檔案，執行指令前仍會問你。",
    }
    ModePlan {
        en: "Plan",
        zh_hant: "規劃",
    }
    ModePlanTold {
        en: "Only reads and plans. Doesn’t change files.",
        zh_hant: "只讀取和規劃，不會修改檔案。",
    }
    ModeAuto {
        en: "Auto",
        zh_hant: "自動",
    }
    ModeAutoTold {
        en: "Claude decides when to ask. Some commands may run without asking.",
        zh_hant: "由 Claude 判斷要不要問你，有些指令可能不會問就執行。",
    }
    ModeBypass {
        en: "Bypass Permissions",
        zh_hant: "略過權限",
    }
    EffortIs {
        en: "Effort:",
        zh_hant: "推理強度：",
    }
    PermissionsAre {
        en: "Permissions:",
        zh_hant: "權限：",
    }
    Recommended {
        en: "Recommended",
        zh_hant: "推薦",
    }
    SwitchingTo {
        en: "Switching to {name}…",
        zh_hant: "正在換成 {name}…",
    }
    TurningOnUltracode {
        en: "Turning on Ultracode…",
        zh_hant: "正在開啟 Ultracode…",
    }
    TurningOffUltracode {
        en: "Turning off Ultracode…",
        zh_hant: "正在關閉 Ultracode…",
    }
    UltracodeTold {
        en: "Changes only apply to this chat.",
        zh_hant: "只會改這個聊天。",
    }
    UltracodeWhenDone {
        en: "The agent is working. Change it once it’s done.",
        zh_hant: "Agent 正在工作。等它完成後再變更。",
    }
    UltracodeNeedsUpdate {
        en: "Update the host service to change this.",
        zh_hant: "請更新主機服務，才能變更。",
    }
    UltracodeUnreadable {
        en: "Couldn’t tell whether Ultracode is on. Try again in a moment.",
        zh_hant: "無法確認 Ultracode 是否開啟，請稍後再試。",
    }
    AnswerToSwitch {
        en: "The agent is waiting for your reply. Answer first, then change the model or permissions.",
        zh_hant: "Agent 正在等你回覆。先回答，再切換模型或權限。",
    }
    LoadingCommands {
        en: "Loading Commands…",
        zh_hant: "正在載入指令…",
    }
    AttachFiles {
        en: "Attach Files…",
        zh_hant: "附加檔案…",
    }
    RemoveNamed {
        en: "Remove {name}",
        zh_hant: "移除 {name}",
    }
    PastedImage {
        en: "Pasted image",
        zh_hant: "貼上的圖片",
    }
    UploadingNamed {
        en: "{name}, {percent}% uploaded",
        zh_hant: "{name}，已上傳 {percent}%",
    }
    NotUploaded {
        en: "Not uploaded",
        zh_hant: "沒有上傳",
    }
    ReadingFile {
        en: "Reading…",
        zh_hant: "正在讀取…",
    }
    ReadingFiles {
        en: "Reading files…",
        zh_hant: "正在讀取檔案…",
    }
    SendsAfterUpload {
        en: "Sends when the upload finishes. To leave something out, click ×.",
        zh_hant: "上傳完成後自動送出。不想傳的，按 × 移除。",
    }
    UploadFailed {
        en: "Couldn’t Upload the File to the Host",
        zh_hant: "無法把檔案上傳到主機",
    }
    UploadDisconnected {
        en: "The connection dropped. Your message wasn’t sent, and your other attachments are still here.",
        zh_hant: "連線中斷了。訊息沒有送出，其他附件都還在。",
    }
    UploadNotDone {
        en: "Your message wasn’t sent, and your other attachments are still here.",
        zh_hant: "訊息沒有送出，其他附件都還在。",
    }
    UploadUsesQuota {
        en: "Uploading the rest through the relay uses your Cloudflare quota. Your message wasn’t sent, and your attachments are still here.",
        zh_hant: "經 Cloudflare 中繼繼續上傳會用到額度。訊息沒有送出，附件都還在。",
    }
    UploadStopped {
        en: "Upload Stopped",
        zh_hant: "已停止上傳",
    }
    UploadChatChanged {
        en: "This chat may have moved to another conversation. Your message wasn’t sent, and it’s still here with your attachments. Check the chat before you send it again.",
        zh_hant: "這個聊天可能已經換成別的對話。訊息沒有送出，文字和附件都還在。確認聊天後再送一次。",
    }
    UploadReadOnly {
        en: "This computer can only watch. Your message wasn’t sent, and your attachments are still here.",
        zh_hant: "這台電腦只能看，不能操作。訊息沒有送出，附件都還在。",
    }
    UploadTooOld {
        en: "Purrdr on the host needs an update. Your message wasn’t sent, and your attachments are still here.",
        zh_hant: "主機上的 Purrdr 需要更新。訊息沒有送出，附件都還在。",
    }
    UploadBusy {
        en: "The host is busy. Wait a moment, then try again. Your message wasn’t sent, and your attachments are still here.",
        zh_hant: "主機正在忙，等一下再試。訊息沒有送出，附件都還在。",
    }
    UploadHerdr {
        en: "Make sure herdr is running on the host. Your message wasn’t sent, and your attachments are still here.",
        zh_hant: "請確認主機上的 herdr 正在執行。訊息沒有送出，附件都還在。",
    }
    NotAdded {
        en: "“{name}” Wasn’t Added",
        zh_hant: "「{name}」沒有加入",
    }
    TooLargeToAttach {
        en: "It’s {size}. Images can be up to 20 MB, and other files up to 25 MB.",
        zh_hant: "它有 {size}。圖片最多 20 MB，其他檔案最多 25 MB。",
    }
    CannotReadFile {
        en: "Purrdr couldn’t read it. Folders can’t be attached.",
        zh_hant: "Purrdr 讀不到這個項目。資料夾不能附加。",
    }
    TooManyAttachments {
        en: "You Can Attach up to 10 Items",
        zh_hant: "一則訊息最多附加 10 個項目",
    }
    OthersNotAdded {
        en: "The other {count} weren’t added.",
        zh_hant: "多選的 {count} 個沒有加入。",
    }
    OneNotAdded {
        en: "The other one wasn’t added.",
        zh_hant: "多選的 1 個沒有加入。",
    }
    MoreAttachments {
        en: "{count} more",
        zh_hant: "另外 {count} 個",
    }
    UpdateToAttach {
        en: "Update the Host Service to Attach Files",
        zh_hant: "更新主機服務後，才能附加檔案",
    }
    UseQuota {
        en: "Use Cloudflare Quota?",
        zh_hant: "要使用 Cloudflare 額度嗎？",
    }
    OneUsesQuota {
        en: "“{name}” is {size}. Sending it through the relay uses part of your Cloudflare free quota.",
        zh_hant: "「{name}」大小為 {size}。經中繼傳送會用掉一部分你 Cloudflare 帳號的免費額度。",
    }
    SomeUseQuota {
        en: "These {count} attachments are {size} in total. Sending them through the relay uses part of your Cloudflare free quota.",
        zh_hant: "這 {count} 個附件共 {size}。經中繼傳送會用掉一部分你 Cloudflare 帳號的免費額度。",
    }
    SendThroughRelay {
        en: "Send",
        zh_hant: "傳送",
    }
    DropToAttach {
        en: "Drop to Attach",
        zh_hant: "放開以附加",
    }
    DropLimits {
        en: "Up to 10 items. Images up to 20 MB, other files up to 25 MB.",
        zh_hant: "最多 10 個。圖片 20 MB、其他檔案 25 MB 以內。",
    }
    OnlyWatches {
        en: "This computer can only watch",
        zh_hant: "這台電腦只能看，不能傳訊息",
    }
    PairAgainToSend {
        en: "To change this, pair again on {name} without choosing read-only.",
        zh_hant: "要改成可以操作，請在 {name} 重新配對，不要選唯讀。",
    }
    MayContainSecret {
        en: "Message May Contain a Secret",
        zh_hant: "訊息裡有像密鑰的內容",
    }
    CheckedOnlyHere {
        en: "Checked only on this computer. Nothing was sent anywhere.",
        zh_hant: "只在這台電腦檢查，內容沒有送到任何地方。",
    }
    SendAnyway {
        en: "Send Anyway",
        zh_hant: "仍要送出",
    }
    BackToEditing {
        en: "Back to Editing",
        zh_hant: "返回編輯",
    }
    OnLine {
        en: "Line {line}",
        zh_hant: "第 {line} 行",
    }
    OnQuotedLine {
        en: "Quote, line {line}",
        zh_hant: "引用第 {line} 行",
    }
    FillIn {
        en: "Fill In",
        zh_hant: "填入",
    }
    Suggestion {
        en: "Suggestion: {name}, Fill In",
        zh_hant: "建議：{name}，填入",
    }
    ReplyTo {
        en: "Reply to {name}",
        zh_hant: "回覆 {name}",
    }
    ReplyToSelectedText {
        en: "Reply to Selected Text",
        zh_hant: "回覆選取的文字",
    }
    ReplyToWholeMessage {
        en: "Reply to Whole Message",
        zh_hant: "回覆整則訊息",
    }
    ReplyToPartEllipsis {
        en: "Reply to Part of Message…",
        zh_hant: "回覆部分文字…",
    }
    ReplyToPart {
        en: "Reply to Part of Message",
        zh_hant: "回覆部分文字",
    }
    ReplyToPartTold {
        en: "Hold Shift and use the arrow keys to select the text to reply to.",
        zh_hant: "按住 Shift 再用方向鍵，選取要回覆的文字。",
    }
    CannotReplyNow {
        en: "You can’t reply in this chat right now.",
        zh_hant: "現在不能在這個聊天回覆。",
    }
    MessageText {
        en: "Message Text",
        zh_hant: "訊息內容",
    }
    Reply {
        en: "Reply",
        zh_hant: "回覆",
    }
    CopyWholeMessage {
        en: "Copy Whole Message",
        zh_hant: "拷貝整則訊息",
    }
    RemoveQuote {
        en: "Remove Quote",
        zh_hant: "移除引用",
    }
    PrivateKeyFound {
        en: "Private key",
        zh_hant: "私鑰",
    }
    AwsKeyFound {
        en: "AWS key",
        zh_hant: "AWS 金鑰",
    }
    GitHubTokenFound {
        en: "GitHub token",
        zh_hant: "GitHub token",
    }
    SkKeyFound {
        en: "sk- key",
        zh_hant: "sk- 金鑰",
    }
    GitLabTokenFound {
        en: "GitLab token",
        zh_hant: "GitLab token",
    }
    NpmTokenFound {
        en: "npm token",
        zh_hant: "npm token",
    }
    HuggingFaceTokenFound {
        en: "Hugging Face token",
        zh_hant: "Hugging Face token",
    }
    SlackTokenFound {
        en: "Slack token",
        zh_hant: "Slack token",
    }
    GoogleApiKeyFound {
        en: "Google API key",
        zh_hant: "Google API 金鑰",
    }
    JwtFound {
        en: "JWT",
        zh_hant: "JWT",
    }
    PasswordFound {
        en: "Password (password=)",
        zh_hant: "密碼（password=）",
    }
    NoMatchingCommands {
        en: "No Matching Commands",
        zh_hant: "沒有符合的指令",
    }
    SentAsItIs {
        en: "Press {key} to send it as is.",
        zh_hant: "按 {key} 會照原樣送出。",
    }
    CommandsMayBeIncomplete {
        en: "This list may be incomplete. The host took too long to list every command.",
        zh_hant: "這份清單可能不完整：主機列出所有指令花了太久。",
    }
    SlashMenuKeys {
        en: "↑ ↓ to choose · {key} to insert · Esc to close",
        zh_hant: "↑ ↓ 選取 · {key} 放進輸入框 · Esc 關閉",
    }
    OnlyMidSentence {
        en: "Only items that work mid-sentence are listed",
        zh_hant: "文中只列可以放在句子裡的項目",
    }
    UpdateToListCommands {
        en: "Update the Host Service to List Commands",
        zh_hant: "更新主機服務後，才會列出指令",
    }
    UpdateToSeeCommands {
        en: "Update the Host Service to See Commands and Skills",
        zh_hant: "更新主機服務，才看得到指令與 skill",
    }
    Commands {
        en: "Commands",
        zh_hant: "指令",
    }
    BuiltInCommand {
        en: "Built-in",
        zh_hant: "內建",
    }
    ProjectCommand {
        en: "Project",
        zh_hant: "專案",
    }
    PersonalCommand {
        en: "Personal",
        zh_hant: "個人",
    }
    OtherCommand {
        en: "Other",
        zh_hant: "其他",
    }
    RunsOnTheHost {
        en: "This runs on the host and won’t be sent to {agent}.",
        zh_hant: "這會在主機上執行，不會送給 {agent}。",
    }
    ResultInTheTerminal {
        en: "To see the result, open the terminal.",
        zh_hant: "結果請到終端機看。",
    }
    RanOnHost {
        en: "Ran on host",
        zh_hant: "在主機執行",
    }
    RunningOnHost {
        en: "On host · {time}",
        zh_hant: "在主機執行 · {time}",
    }
    HostCommandEnded {
        en: "Ended",
        zh_hant: "已結束",
    }
    HostCommandDone {
        en: "Done",
        zh_hant: "完成",
    }
    HostCommandDidNotSucceed {
        en: "Didn’t succeed (code {code})",
        zh_hant: "沒有成功（代碼 {code}）",
    }
    Seconds {
        en: "{seconds} sec",
        zh_hant: "{seconds} 秒",
    }
    MinutesAndSeconds {
        en: "{minutes} min {seconds} sec",
        zh_hant: "{minutes} 分 {seconds} 秒",
    }
    UpdateToSwitch {
        en: "Update the Host Service to See and Change the Model",
        zh_hant: "更新主機服務後，才能查看與切換模型",
    }
    RunOnNamedHost {
        en: "Run this on {name}:",
        zh_hant: "在 {name} 執行這個指令：",
    }
    StillUsing {
        en: "Still Using {now}, Not {wanted}",
        zh_hant: "沒有換成 {wanted}，仍使用 {now}",
    }
    StillSetTo {
        en: "Still {now}, Not {wanted}",
        zh_hant: "沒有換成「{wanted}」，仍是「{now}」",
    }
    NotSwitchedTo {
        en: "Couldn’t Switch to {wanted}",
        zh_hant: "沒有換成「{wanted}」",
    }
    UltracodeStillOn {
        en: "Ultracode Is Still On",
        zh_hant: "Ultracode 仍然開啟",
    }
    UltracodeStillOff {
        en: "Ultracode Is Still Off",
        zh_hant: "Ultracode 仍然關閉",
    }
    UltracodeNotChanged {
        en: "Couldn’t Change Ultracode",
        zh_hant: "沒有變更 Ultracode",
    }
    MayHaveSwitched {
        en: "May Not Have Switched to {name}",
        zh_hant: "不確定有沒有換成 {name}",
    }
    MayHaveChangedUltracode {
        en: "Ultracode May Not Have Changed",
        zh_hant: "不確定有沒有變更 Ultracode",
    }
    MayHaveSwitchedTold {
        en: "The connection dropped before the host answered. Purrdr won’t send it again. The host’s real setting shows after it reconnects.",
        zh_hant: "連線在主機回覆前中斷了。Purrdr 不會再送一次；連上後會顯示主機實際的設定。",
    }
    SwitchModelWhenDone {
        en: "The agent is working. Change the model once it’s done.",
        zh_hant: "Agent 正在工作。完成後再更換模型。",
    }
    SwitchWhenDone {
        en: "The agent is working. Change it once it’s done.",
        zh_hant: "Agent 正在工作。完成後再變更。",
    }
    AnswerThenSwitch {
        en: "The agent is waiting for your reply. Answer first, then try again.",
        zh_hant: "Agent 正在等你回覆。先回答，再試一次。",
    }
    ModeNotTurnedOn {
        en: "{name} isn’t turned on for this chat. Start a new chat with it turned on to use it.",
        zh_hant: "這個聊天沒有開啟「{name}」。請新增聊天並開啟它再使用。",
    }
    SettingNotOffered {
        en: "The host doesn’t offer this right now.",
        zh_hant: "主機現在沒有這個選項。",
    }
    AgentCannotSwitch {
        en: "This agent can’t change this from here. Change it in the terminal.",
        zh_hant: "這個 Agent 不能在這裡變更。請在終端機裡變更。",
    }
    SwitchNotConfirmed {
        en: "The host couldn’t confirm the change.",
        zh_hant: "主機沒有確認到變更。",
    }
    NotSwitchedChatChanged {
        en: "This chat is running another conversation now. Nothing was sent.",
        zh_hant: "這個聊天已經換成別的對話，什麼都沒送出。",
    }
    HerdrToSwitch {
        en: "You can change this once herdr is running on the host.",
        zh_hant: "主機上的 herdr 執行後，就能變更。",
    }
    NotSwitchedOffline {
        en: "The host couldn’t be reached. Nothing was changed.",
        zh_hant: "連不到主機，沒有變更。",
    }
    ModeDontAsk {
        en: "Don’t Ask",
        zh_hant: "不詢問",
    }
    ModeNotApplied {
        en: "The Chat Started, but the Permission Mode Is Still {name}",
        zh_hant: "聊天已開始，但權限模式仍是「{name}」",
    }
    ModeNotAppliedTold {
        en: "You can change it again in the message box.",
        zh_hant: "可以在輸入框裡再換一次。",
    }
    ModeBypassTold {
        en: "Never asks. Edits files and runs any command.",
        zh_hant: "完全不問，直接修改檔案和執行任何指令。",
    }
    TerminalOnly {
        en: "Terminal Only",
        zh_hant: "只有終端機",
    }
    TerminalOnlyTold {
        en: "Opens a tab without an agent, so you can run your own commands in the terminal.",
        zh_hant: "開一個沒有 Agent 的 Tab，直接在終端機執行你的指令。",
    }
    StartTerminal {
        en: "Open Terminal",
        zh_hant: "打開終端機",
    }
    NotStartedChoice {
        en: "{host} no longer offers what you chose. Check the choices, then try again.",
        zh_hant: "{host} 已經沒有你選的項目。請確認選項，再試一次。",
    }
    ChatNotStarted {
        en: "The Chat Didn’t Start",
        zh_hant: "沒有開始",
    }
    MayHaveStarted {
        en: "The Chat May or May Not Have Started",
        zh_hant: "不確定有沒有開始",
    }
    MayHaveStartedTold {
        en: "The connection dropped before the host answered. Reading your chats again. You can’t start another until that’s done.",
        zh_hant: "連線在主機回覆前中斷了。正在重新讀取聊天列表，讀完之前不能再開始一次。",
    }
    NotStartedOffline {
        en: "{host} went offline. Try again when it’s back online.",
        zh_hant: "{host} 離線了。恢復連線後再試一次。",
    }
    NotStartedTooOld {
        en: "Update Purrdr on {host}, then try again.",
        zh_hant: "請更新 {host} 上的 Purrdr，再試一次。",
    }
    NotStartedHerdr {
        en: "herdr on {host} didn’t answer. Make sure it’s running, then try again.",
        zh_hant: "{host} 的 herdr 沒有回應。請確認它正在執行，再試一次。",
    }
    NotStartedHerdrTooOld {
        en: "Update herdr on {host}, then try again.",
        zh_hant: "請更新 {host} 上的 herdr，再試一次。",
    }
    NotStartedNoWorkspace {
        en: "That workspace was closed. Choose another one, then try again.",
        zh_hant: "那個 Workspace 已經關閉。請改選別的，再試一次。",
    }
    NotStartedUnsupported {
        en: "{agent} can’t be started from here. Choose another agent.",
        zh_hant: "不能從這裡啟動 {agent}。請改選別的 Agent。",
    }
    NotStartedRefused {
        en: "{agent} didn’t start on {host}. Make sure it’s installed, then try again.",
        zh_hant: "{agent} 沒有在 {host} 上啟動。請確認已經安裝，再試一次。",
    }
    NotStartedInUse {
        en: "The new tab is already in use. Try again to open another one.",
        zh_hant: "新開的 Tab 已經有別的程式在用。再試一次會開另一個。",
    }
    NotStartedNotFound {
        en: "The chat isn’t on {host}, so you can start it again.",
        zh_hant: "{host} 上沒有這個聊天，可以再開始一次。",
    }
    NotStartedLeftATab {
        en: "The chat isn’t on {host}, but there’s a new tab in {workspace} that may be empty. You can start the chat again.",
        zh_hant: "{host} 上沒有這個聊天，但 {workspace} 多了一個 Tab，可能是空的。可以再開始一次。",
    }
    NotStartedSessionGone {
        en: "This session’s history is no longer on {host}. Choose another one.",
        zh_hant: "這個 session 的對話紀錄已經不在 {host} 上。請改選別的。",
    }
    ChatOrSession {
        en: "What to Open",
        zh_hant: "要開什麼",
    }
    ANewChat {
        en: "New Chat",
        zh_hant: "新的聊天",
    }
    OldSession {
        en: "Old Session",
        zh_hant: "舊的 session",
    }
    OldSessions {
        en: "Old sessions",
        zh_hant: "舊的 session",
    }
    SearchSessions {
        en: "Search the listed sessions",
        zh_hant: "在列出的 session 中搜尋",
    }
    OnlyRecentSessions {
        en: "Lists only recent Claude Code and Codex sessions, up to 50.",
        zh_hant: "只列出 Claude Code 與 Codex 最近的 session，最多 50 筆。",
    }
    LoadingSessions {
        en: "Loading old sessions…",
        zh_hant: "正在讀取舊的 session…",
    }
    NoSessions {
        en: "No Old Sessions on This Host",
        zh_hant: "這台主機上沒有舊的 session",
    }
    NoSessionsTold {
        en: "Claude Code and Codex chats you close show up here.",
        zh_hant: "關閉的 Claude Code 與 Codex 聊天會出現在這裡。",
    }
    NoSessionsFound {
        en: "No Results for “{name}”",
        zh_hant: "找不到「{name}」",
    }
    NoSessionsFoundTold {
        en: "Only recent sessions are searched, up to 50. Try another word, or choose another host.",
        zh_hant: "只搜尋最近的 session，最多 50 筆。換一個字，或改選別台主機。",
    }
    SessionsUnreadable {
        en: "Can’t Load Old Sessions",
        zh_hant: "無法讀取舊的 session",
    }
    SessionsUnreadableTold {
        en: "The host didn’t answer. Make sure it’s on and online.",
        zh_hant: "主機沒有回應。請確認主機已開機，而且連得上網路。",
    }
    SessionsOnlyWatching {
        en: "This Computer Can Only Watch {name}",
        zh_hant: "這台電腦在 {name} 只能看，不能接續 session",
    }
    PairAgainToResume {
        en: "You can’t resume sessions here. To change this, pair again on {name} without choosing read-only, or choose another host.",
        zh_hant: "要改成可以操作，請在 {name} 重新配對，不要選唯讀；或改選別台主機。",
    }
    UpdateToResume {
        en: "Update the Host Service to Resume Old Sessions",
        zh_hant: "更新主機服務才能接續舊的 session",
    }
    SomeMayBeOpen {
        en: "Can’t Tell Which Sessions Are Open",
        zh_hant: "無法確認哪些 session 已經打開",
    }
    SomeMayBeOpenTold {
        en: "Before you resume one, check your chat list so you don’t open the same chat twice.",
        zh_hant: "接續前，請先看聊天列表裡有沒有同一個聊天，以免重複打開。",
    }
    ReadAgain {
        en: "Reload",
        zh_hant: "重新讀取",
    }
    UntitledSession {
        en: "Untitled session",
        zh_hant: "沒有標題的 session",
    }
    SessionFolderUnknown {
        en: "Purrdr can’t show this session’s folder, so it can’t resume it. Resume it in a terminal on the host.",
        zh_hant: "Purrdr 無法顯示這個 session 的資料夾，所以不能從這裡接續。請在主機的終端機接續。",
    }
    NextMessage {
        en: "Message (Optional)",
        zh_hant: "訊息（選填）",
    }
    NextMessageHint {
        en: "What’s next?",
        zh_hant: "接下來要做什麼？",
    }
    ResumeSession {
        en: "Resume",
        zh_hant: "接續",
    }
    ResumingSession {
        en: "Resuming…",
        zh_hant: "正在接續…",
    }
    NotStartedUnknown {
        en: "Something went wrong on {host}. Try again.",
        zh_hant: "{host} 發生問題。請再試一次。",
    }
    DiscardNewChat {
        en: "Discard This New Chat?",
        zh_hant: "要放棄這個新聊天嗎？",
    }
    DiscardNewChatTold {
        en: "What you’ve filled in won’t be kept.",
        zh_hant: "填好的內容不會保留。",
    }
    Discard {
        en: "Discard",
        zh_hant: "放棄",
    }
    KeepEditing {
        en: "Keep Editing",
        zh_hant: "繼續編輯",
    }
    Diagram {
        en: "Diagram",
        zh_hant: "圖表",
    }
    Formula {
        en: "Formula",
        zh_hant: "數學式",
    }
    Enlarge {
        en: "Enlarge",
        zh_hant: "放大",
    }
    EnlargeDiagram {
        en: "Enlarge Diagram",
        zh_hant: "放大圖表",
    }
    CopySource {
        en: "Copy Source",
        zh_hant: "拷貝原始內容",
    }
    DragAndScroll {
        en: "Drag to move, scroll to zoom",
        zh_hant: "拖曳移動，捲動縮放",
    }
    DrawingDiagram {
        en: "Drawing the diagram…",
        zh_hant: "正在畫圖表…",
    }
    DiagramHasMistake {
        en: "The diagram has a mistake, so here is the source.",
        zh_hant: "圖表內容有誤，所以顯示原文。",
    }
    DiagramTooLarge {
        en: "The diagram is too large to draw.",
        zh_hant: "圖表太大，無法畫出。",
    }
    DiagramTookTooLong {
        en: "Drawing the diagram took too long.",
        zh_hant: "畫圖表花太久，已停止。",
    }
    DiagramNotSupported {
        en: "This kind of diagram isn’t supported.",
        zh_hant: "不支援這種圖表。",
    }
    FormulaNotTypeset {
        en: "Couldn’t typeset this formula.",
        zh_hant: "無法排版這個數學式。",
    }
    UntitledFolder {
        en: "untitled folder",
        zh_hant: "未命名資料夾",
    }
    FileManagement {
        en: "File Management",
        zh_hant: "檔案管理",
    }
    FilesOnHost {
        en: "Files — {name}",
        zh_hant: "檔案 — {name}",
    }
    OpenFilesWindow {
        en: "Open Files Window",
        zh_hant: "打開檔案視窗",
    }
    OpenFilesWindowOffMac {
        en: "Open Files Window",
        zh_hant: "開啟檔案視窗",
    }
    HostOfflineInMenu {
        en: "{name} (Offline)",
        zh_hant: "{name}（離線）",
    }
    FilesNotOnYet {
        en: "File Management Isn’t On Yet",
        zh_hant: "檔案管理還沒開啟",
    }
    FilesNotOnYetTold {
        en: "Turn it on to view and manage the files on {name} from this computer.",
        zh_hant: "開啟後，就能在這台電腦上查看並管理 {name} 的檔案。",
    }
    FilesMayBrowse {
        en: "Browse the folders you allow on the host",
        zh_hant: "瀏覽主機上你允許的資料夾",
    }
    FilesMayTransfer {
        en: "Download and upload files",
        zh_hant: "下載與上傳檔案",
    }
    FilesMayChange {
        en: "Rename, move, copy, and delete files",
        zh_hant: "重新命名、移動、拷貝與刪除檔案",
    }
    PrivateFilesNeverShown {
        en: "Keys, passwords and other private files are never shown.",
        zh_hant: "金鑰、密碼等私密檔案一律不會顯示。",
    }
    TurnOnFiles {
        en: "Turn On File Management",
        zh_hant: "開啟檔案管理",
    }
    FilesSwitchTold {
        en: "View and manage the files on {name} from this computer. Each host has its own switch.",
        zh_hant: "在這台電腦上查看並管理 {name} 的檔案。其他主機各自開關。",
    }
    FilesHeading {
        en: "Files",
        zh_hant: "檔案",
    }
    AllowedFoldersHeading {
        en: "Allowed Folders",
        zh_hant: "允許的資料夾",
    }
    AllowedFoldersEllipsis {
        en: "Allowed Folders…",
        zh_hant: "允許的資料夾…",
    }
    AllowedFoldersOnHost {
        en: "You can only change these on the host. To add a folder, run this on {name}:",
        zh_hant: "允許的資料夾只能在主機上改。要加一個資料夾，在 {name} 執行：",
    }
    NoAllowedFolders {
        en: "No folders are allowed yet.",
        zh_hant: "還沒有允許的資料夾。",
    }
    CannotFindFolder {
        en: "Can’t Find a Folder?",
        zh_hant: "找不到資料夾？",
    }
    SearchFolder {
        en: "Search Folder",
        zh_hant: "搜尋這個資料夾",
    }
    FileName {
        en: "Name",
        zh_hant: "名稱",
    }
    FileDateModified {
        en: "Date Modified",
        zh_hant: "修改時間",
    }
    FileSize {
        en: "Size",
        zh_hant: "大小",
    }
    SortFiles {
        en: "Sort",
        zh_hant: "排序",
    }
    AToZ {
        en: "A to Z",
        zh_hant: "由 A 到 Z",
    }
    ZToA {
        en: "Z to A",
        zh_hant: "由 Z 到 A",
    }
    NewestFirst {
        en: "Newest First",
        zh_hant: "從新到舊",
    }
    OldestFirst {
        en: "Oldest First",
        zh_hant: "從舊到新",
    }
    LargestFirst {
        en: "Largest First",
        zh_hant: "從大到小",
    }
    SmallestFirst {
        en: "Smallest First",
        zh_hant: "從小到大",
    }
    FileList {
        en: "Files in {name}",
        zh_hant: "「{name}」裡的檔案",
    }
    FilePath {
        en: "Path",
        zh_hant: "路徑",
    }
    OneItem {
        en: "1 item",
        zh_hant: "1 個項目",
    }
    ManyItems {
        en: "{count} items",
        zh_hant: "{count} 個項目",
    }
    ItemsSelected {
        en: "{name} of {count} selected",
        zh_hant: "已選取 {name} 個，共 {count} 個項目",
    }
    OneItemFound {
        en: "1 item found",
        zh_hant: "找到 1 個項目",
    }
    ManyItemsFound {
        en: "{count} items found",
        zh_hant: "找到 {count} 個項目",
    }
    OnlySearchingIn {
        en: "Searching only in “{name}”",
        zh_hant: "只搜尋「{name}」這個資料夾",
    }
    FolderIsEmpty {
        en: "This Folder Is Empty",
        zh_hant: "這個資料夾是空的",
    }
    FolderIsEmptyTold {
        en: "Drag files here, or choose Upload File.",
        zh_hant: "把檔案拖進來，或按「上傳檔案」。",
    }
    LoadingFolder {
        en: "Loading folder…",
        zh_hant: "正在讀取資料夾…",
    }
    ReloadsWhenBack {
        en: "This folder reloads when you reconnect.",
        zh_hant: "連上後會重新讀取這個資料夾。",
    }
    CannotShowFolder {
        en: "Can’t Show This Folder",
        zh_hant: "無法顯示這個資料夾",
    }
    FolderNotPermitted {
        en: "The host doesn’t have permission to read this folder.",
        zh_hant: "主機沒有讀取這個資料夾的權限。",
    }
    FolderNotThere {
        en: "This folder is no longer on the host.",
        zh_hant: "主機上已經沒有這個資料夾。",
    }
    FolderNotAllowedTold {
        en: "This folder isn’t in the folders you allow.",
        zh_hant: "這個資料夾不在你允許管理的資料夾之內。",
    }
    HowToAddFolder {
        en: "How to Add It",
        zh_hant: "看怎麼加入",
    }
    OnlyFirstItems {
        en: "Showing the first {count} items. Searching or sorting loads the rest.",
        zh_hant: "顯示前 {count} 個項目。搜尋或改變排序時會載入全部。",
    }
    LoadingOtherItems {
        en: "Loading the rest of this folder… {count} items so far.",
        zh_hant: "正在載入其餘的項目…目前有 {count} 個。",
    }
    OtherItemsNotLoaded {
        en: "Only the first {count} items were loaded. Search and sort don’t cover the rest.",
        zh_hant: "只載入了前 {count} 個項目，搜尋與排序不包含其餘的項目。",
    }
    LoadMoreItems {
        en: "Load More",
        zh_hant: "載入更多",
    }
    OnlyViewsSoNoRetry {
        en: "This computer can only view this host, so it can’t try again.",
        zh_hant: "這台電腦只能查看這台主機，不能再試一次。",
    }
    OnlyViewsSoNoUploadRetry {
        en: "This computer can only view this host, so uploads can’t be tried again.",
        zh_hant: "這台電腦只能查看這台主機，上傳不能再試一次。",
    }
    OnlyBrowseAndDownload {
        en: "This computer is paired as read-only. You can only browse and download.",
        zh_hant: "這台電腦配對成唯讀，只能瀏覽與下載。",
    }
    ReadOnlyInFilesMenu {
        en: "Read-Only: Can’t Change Files",
        zh_hant: "唯讀配對，不能更改檔案",
    }
    UpdateToManageFiles {
        en: "Update the Host Service to Manage Files",
        zh_hant: "更新主機服務才能管理檔案",
    }
    UpdateToUploadFiles {
        en: "Update the host service on {name} to upload.",
        zh_hant: "更新 {name} 的主機服務後才能上傳。",
    }
    HostServiceNeedsVersion {
        en: "The host service on {name} is {now}. This needs {needed} or later.",
        zh_hant: "{name} 的主機服務是 {now}，需要 {needed} 或更新的版本。",
    }
    HostServiceIsOld {
        en: "The host service on {name} doesn’t have this yet.",
        zh_hant: "{name} 的主機服務還沒有這個功能。",
    }
    NamedFileIsGone {
        en: "“{name}” Is No Longer on the Host",
        zh_hant: "「{name}」已經不在主機上",
    }
    FileIsGoneTold {
        en: "It may have been moved or deleted. The list is up to date now.",
        zh_hant: "可能被移動或刪除了。清單已更新。",
    }
    ShowInFilesWindow {
        en: "Show in Files Window",
        zh_hant: "在檔案視窗中顯示",
    }
    CannotShowInFiles {
        en: "Can’t Show It in the Files Window",
        zh_hant: "無法在檔案視窗中顯示",
    }
    OutsideAllowed {
        en: "“{name}” isn’t in an allowed folder.",
        zh_hant: "「{name}」不在允許的資料夾裡。",
    }
    OpenFile {
        en: "Open",
        zh_hant: "打開",
    }
    OpenFileOffMac {
        en: "Open",
        zh_hant: "開啟",
    }
    QuickLook {
        en: "Quick Look",
        zh_hant: "快速查看",
    }
    DownloadEllipsis {
        en: "Download…",
        zh_hant: "下載…",
    }
    UploadEllipsis {
        en: "Upload File…",
        zh_hant: "上傳檔案…",
    }
    UploadShort {
        en: "Upload…",
        zh_hant: "上傳…",
    }
    MoveToEllipsis {
        en: "Move To…",
        zh_hant: "移動到…",
    }
    CopyToEllipsis {
        en: "Copy To…",
        zh_hant: "拷貝到…",
    }
    DeleteEllipsis {
        en: "Delete…",
        zh_hant: "刪除…",
    }
    DeleteFiles {
        en: "Delete",
        zh_hant: "刪除",
    }
    NewFolder {
        en: "New Folder",
        zh_hant: "新增資料夾",
    }
    GoMenu {
        en: "Go",
        zh_hant: "前往",
    }
    GoForward {
        en: "Forward",
        zh_hant: "往前",
    }
    UpFolder {
        en: "Enclosing Folder",
        zh_hant: "上層資料夾",
    }
    RenamingHelp {
        en: "Press Return to finish, or Esc to cancel",
        zh_hant: "按 Return 完成，按 Esc 取消",
    }
    RenamingHelpOffMac {
        en: "Press Enter to finish, or Esc to cancel",
        zh_hant: "按 Enter 完成，按 Esc 取消",
    }
    NewNameFor {
        en: "New name for “{name}”",
        zh_hant: "「{name}」的新名稱",
    }
    BadFileName {
        en: "You can’t use this name.",
        zh_hant: "不能使用這個檔案名稱。",
    }
    BadFileNameTold {
        en: "Choose another name, or press Esc to cancel.",
        zh_hant: "換一個名稱，或按 Esc 取消。",
    }
    NameTaken {
        en: "An item with this name already exists in this folder.",
        zh_hant: "這個資料夾裡已經有同名的項目。",
    }
    MoveOneTo {
        en: "Move “{name}” To",
        zh_hant: "把「{name}」移動到",
    }
    MoveManyTo {
        en: "Move {count} Items To",
        zh_hant: "把 {count} 個項目移動到",
    }
    CopyOneTo {
        en: "Copy “{name}” To",
        zh_hant: "把「{name}」拷貝到",
    }
    CopyManyTo {
        en: "Copy {count} Items To",
        zh_hant: "把 {count} 個項目拷貝到",
    }
    MoveHere {
        en: "Move Here",
        zh_hant: "移到這裡",
    }
    CopyHere {
        en: "Copy Here",
        zh_hant: "拷貝到這裡",
    }
    CannotGoInside {
        en: "A folder can’t go inside itself. Choose another folder and try again.",
        zh_hant: "資料夾不能放進它自己裡面。選別的資料夾再試一次。",
    }
    AlreadyIn {
        en: "“{name}” Is Already in “{folder}”",
        zh_hant: "「{folder}」裡已經有「{name}」",
    }
    FolderAlreadyIn {
        en: "A Folder Named “{name}” Is Already in “{folder}”",
        zh_hant: "「{folder}」裡已經有資料夾「{name}」",
    }
    ReplacingUploadTold {
        en: "If you replace it, the version on the host can’t be recovered.",
        zh_hant: "取代後，主機上原本的內容無法復原。",
    }
    ReplacingTold {
        en: "If you replace it, the original file can’t be recovered.",
        zh_hant: "取代後，原本的檔案無法復原。",
    }
    ReplacingFolderTold {
        en: "Replace swaps out the whole folder on the host. It doesn’t merge them. Everything in it now ({count}) will be gone and can’t be recovered.",
        zh_hant: "取代會把主機上的整個資料夾換掉，不會合併。原本在裡面的 {count} 個項目會消失，無法復原。",
    }
    ReplacingFolderUncounted {
        en: "Replace swaps out the whole folder on the host. It doesn’t merge them. Everything in it now will be gone and can’t be recovered.",
        zh_hant: "取代會把主機上的整個資料夾換掉，不會合併。原本在裡面的項目會消失，無法復原。",
    }
    OnlyKeepBoth {
        en: "This host can only keep both. The new file will be named “{name}”. Update the host service to replace or skip.",
        zh_hant: "這台主機只能保留兩者，新的檔案會叫「{name}」。更新主機服務後，就能選取代或略過。",
    }
    DoTheSameForRest {
        en: "Do the same for the other {count} items",
        zh_hant: "其餘 {count} 個同名的項目也這樣處理",
    }
    DoTheSameForOne {
        en: "Do the same for the other item",
        zh_hant: "另 1 個同名的項目也這樣處理",
    }
    Replace {
        en: "Replace",
        zh_hant: "取代",
    }
    Skip {
        en: "Skip",
        zh_hant: "略過",
    }
    KeepBoth {
        en: "Keep Both",
        zh_hant: "保留兩者",
    }
    KeepsBothAs {
        en: "The new item will be named “{name}”.",
        zh_hant: "保留兩者時，新的項目會叫「{name}」。",
    }
    AskToDeleteFile {
        en: "Delete “{name}”?",
        zh_hant: "要刪除「{name}」嗎？",
    }
    AskToDeleteFiles {
        en: "Delete These {count} Items?",
        zh_hant: "要刪除這 {count} 個項目嗎？",
    }
    AskToDeleteFolder {
        en: "Delete the Folder “{name}”?",
        zh_hant: "要刪除資料夾「{name}」嗎？",
    }
    DeletingFileTold {
        en: "It will be permanently deleted from {host}. You can’t get it back.",
        zh_hant: "會從 {host} 永久刪除，無法復原。",
    }
    DeletingFilesTold {
        en: "Files deleted from {host} right away: {files}. You can’t undo it.",
        zh_hant: "{host} 上的 {files} 個檔案會立刻永久刪除，無法復原。",
    }
    DeletingFoldersTold {
        en: "Deleted from {host} right away: files {files}, folders {folders}. You can’t undo it.",
        zh_hant: "{host} 上的 {files} 個檔案與 {folders} 個資料夾會立刻永久刪除，無法復原。",
    }
    CountingFiles {
        en: "Counting the files in “{name}”…",
        zh_hant: "正在計算「{name}」裡有多少檔案…",
    }
    CannotDelete {
        en: "Can’t Delete “{name}”",
        zh_hant: "無法刪除「{name}」",
    }
    HoldsProtectedTold {
        en: "It contains protected files such as keys or passwords. Nothing was deleted.",
        zh_hant: "裡面有金鑰或密碼等受保護的檔案。沒有刪除任何東西。",
    }
    ItemsWereNot {
        en: "{count} Items Weren’t {done}",
        zh_hant: "{count} 個項目沒有{done}",
    }
    OneItemWasNot {
        en: "“{name}” Wasn’t {done}",
        zh_hant: "沒有{done}「{name}」",
    }
    OthersWereDone {
        en: "The other {count} were {done}.",
        zh_hant: "其他 {count} 個已{done}。",
    }
    NothingElseChanged {
        en: "What’s on the host hasn’t changed.",
        zh_hant: "主機上原本的內容沒有變。",
    }
    FolderPartlyDeleted {
        en: "Some of what was in the folder may already be deleted.",
        zh_hant: "資料夾裡的部分內容可能已經刪除。",
    }
    DoneDeleting {
        en: "Deleted",
        zh_hant: "刪除",
    }
    DoneMoving {
        en: "Moved",
        zh_hant: "移動",
    }
    DoneCopying {
        en: "Copied",
        zh_hant: "拷貝",
    }
    DoneRenaming {
        en: "Renamed",
        zh_hant: "重新命名",
    }
    DoneCreating {
        en: "Created",
        zh_hant: "建立",
    }
    DoneUploading {
        en: "Uploaded",
        zh_hant: "上傳",
    }
    DoneDownloading {
        en: "Downloaded",
        zh_hant: "下載",
    }
    NotSureItFinished {
        en: "Not Sure It Finished",
        zh_hant: "不確定有沒有完成",
    }
    NotSureItFinishedTold {
        en: "The connection dropped before the host replied. Purrdr won’t repeat it by itself. Check the files first.",
        zh_hant: "連線在主機回覆前中斷。Purrdr 不會自動再做一次，請先看看目前的檔案。",
    }
    ReloadFolder {
        en: "Reload Folder",
        zh_hant: "重新讀取資料夾",
    }
    MovingItems {
        en: "Moving ({count})…",
        zh_hant: "正在移動 {count} 個項目…",
    }
    CopyingItems {
        en: "Copying ({count})…",
        zh_hant: "正在拷貝 {count} 個項目…",
    }
    DeletingItems {
        en: "Deleting ({count})…",
        zh_hant: "正在刪除 {count} 個項目…",
    }
    ChangingItems {
        en: "Working…",
        zh_hant: "正在處理…",
    }
    FinishedThese {
        en: "{done} {name}",
        zh_hant: "已{done} {name}",
    }
    SameNamesHandled {
        en: "Replaced {replaced}, kept both for {kept}, skipped {skipped}.",
        zh_hant: "取代 {replaced} 個、保留兩者 {kept} 個、略過 {skipped} 個。",
    }
    FileOffline {
        en: "Connection lost",
        zh_hant: "連線中斷",
    }
    FileReadOnly {
        en: "This computer can only look",
        zh_hant: "這台電腦配對成唯讀",
    }
    FileHostOld {
        en: "The host service needs an update",
        zh_hant: "主機服務需要更新",
    }
    FileHostBusy {
        en: "The host is busy",
        zh_hant: "主機正在忙",
    }
    FilesTurnedOff {
        en: "File management is off for this host",
        zh_hant: "這台主機的檔案管理已關閉",
    }
    OutsideAllowedFolders {
        en: "Not in an allowed folder",
        zh_hant: "不在允許的資料夾裡",
    }
    FileNoAccess {
        en: "No permission",
        zh_hant: "沒有權限",
    }
    FileGone {
        en: "No longer on the host",
        zh_hant: "主機上已經沒有",
    }
    FileNotAFolder {
        en: "Not a folder",
        zh_hant: "不是資料夾",
    }
    FileNotAFile {
        en: "Not a file",
        zh_hant: "不是檔案",
    }
    FileDifferentKind {
        en: "A file and a folder can’t replace each other",
        zh_hant: "檔案與資料夾不能互相取代",
    }
    FileHoldsProtected {
        en: "Contains protected files",
        zh_hant: "裡面有受保護的檔案",
    }
    FileDiskFull {
        en: "Host is out of space",
        zh_hant: "主機空間不足",
    }
    FileInUse {
        en: "In use by another program",
        zh_hant: "正在被其他程式使用",
    }
    FileNotText {
        en: "Not plain text",
        zh_hant: "不是純文字",
    }
    FileHostTakesLess {
        en: "Larger than this host accepts",
        zh_hant: "超過這台主機能接受的大小",
    }
    FileHostTakesLessThan {
        en: "{size}, larger than this host accepts",
        zh_hant: "{size}，超過這台主機能接受的大小",
    }
    FileTooLarge {
        en: "Too large for this connection",
        zh_hant: "這個連線方式傳不了這麼大的檔案",
    }
    FileTooLargeAt {
        en: "{size}, too large for this connection",
        zh_hant: "{size}，這個連線方式傳不了這麼大的檔案",
    }
    FileChangedMeanwhile {
        en: "The file changed during the transfer",
        zh_hant: "傳輸途中檔案被改過",
    }
    FileNotCounted {
        en: "Couldn’t count what’s inside",
        zh_hant: "算不出裡面有多少項目",
    }
    FileInterrupted {
        en: "Stopped",
        zh_hant: "已停止",
    }
    FileOnThisComputer {
        en: "Couldn’t read or write on this computer",
        zh_hant: "這台電腦無法讀取或寫入",
    }
    FileIsALink {
        en: "A link, so it was left out",
        zh_hant: "是連結，沒有包含",
    }
    FileUnsure {
        en: "Not sure it finished",
        zh_hant: "不確定有沒有完成",
    }
    FileFailed {
        en: "The host couldn’t do it",
        zh_hant: "主機沒有做到",
    }
    Transfers {
        en: "Transfers",
        zh_hant: "傳輸",
    }
    TransfersUnderWay {
        en: "Transferring {count} items",
        zh_hant: "正在傳輸 {count} 個項目",
    }
    OneTransferUnderWay {
        en: "Transferring 1 item",
        zh_hant: "正在傳輸 1 個項目",
    }
    CancelAll {
        en: "Cancel All",
        zh_hant: "全部取消",
    }
    CancelTransferOf {
        en: "Cancel {name}",
        zh_hant: "取消傳輸「{name}」",
    }
    TransferProgress {
        en: "{done} of {total}",
        zh_hant: "{done} / {total}",
    }
    AboutSecondsLeft {
        en: "about {count} seconds left",
        zh_hant: "剩約 {count} 秒",
    }
    AboutMinutesLeft {
        en: "about {count} minutes left",
        zh_hant: "剩約 {count} 分鐘",
    }
    NamedFolder {
        en: "{name} (folder)",
        zh_hant: "{name}（資料夾）",
    }
    TransferWaiting {
        en: "Waiting",
        zh_hant: "等待中",
    }
    OtherWasDone {
        en: "The other one was {done}.",
        zh_hant: "其他 1 個已{done}。",
    }
    TryOneAgain {
        en: "Try 1 Again",
        zh_hant: "重試這 1 個",
    }
    NotSureDeleted {
        en: "Not Sure the Delete Finished",
        zh_hant: "不確定有沒有刪除完成",
    }
    NotSureMoved {
        en: "Not Sure the Move Finished",
        zh_hant: "不確定有沒有移動完成",
    }
    NotSureCopied {
        en: "Not Sure the Copy Finished",
        zh_hant: "不確定有沒有拷貝完成",
    }
    NotSureRenamed {
        en: "Not Sure the Rename Finished",
        zh_hant: "不確定有沒有重新命名完成",
    }
    NotSureFolderMade {
        en: "Not Sure the Folder Was Created",
        zh_hant: "不確定有沒有建立資料夾",
    }
    NamedInQuotes {
        en: "“{name}”",
        zh_hant: "「{name}」",
    }
    AskToDeleteOnlyFiles {
        en: "Delete These {count} Files?",
        zh_hant: "要刪除這 {count} 個檔案嗎？",
    }
    DeletingNamedTold {
        en: "{names} will be permanently deleted from {host}. You can’t get deleted files back.",
        zh_hant: "{names}會從 {host} 永久刪除。刪除的檔案無法復原。",
    }
    NoFilesHere {
        en: "No “{name}” in “{folder}”",
        zh_hant: "「{folder}」裡沒有「{name}」",
    }
    MayNotBeAllowedYet {
        en: "The folder you want may not be allowed yet.",
        zh_hant: "要找的資料夾可能還沒允許。",
    }
    PairAgainToChange {
        en: "To change files, pair again on {name}.",
        zh_hant: "要更改檔案，請在 {name} 重新配對。",
    }
    ReadOnlyCannotUpload {
        en: "This computer is paired as read-only and can’t upload. You can still drag files out to download them.",
        zh_hant: "這台電腦配對成唯讀，不能上傳。仍可以把檔案拖出去下載。",
    }
    ReadOnlyCannotUploadOffMac {
        en: "This computer is paired as read-only and can’t upload. You can still use Download… to save files.",
        zh_hant: "這台電腦配對成唯讀，不能上傳。仍可以用「下載…」存檔案。",
    }
    OneFolder {
        en: "1 folder",
        zh_hant: "1 個資料夾",
    }
    ManyFolders {
        en: "{count} folders",
        zh_hant: "{count} 個資料夾",
    }
    FilesAndFolders {
        en: "{files} and {folders}",
        zh_hant: "{files}與 {folders}",
    }
    NotEverythingDeleted {
        en: "Not Everything in “{name}” Was Deleted",
        zh_hant: "「{name}」沒有全部刪除",
    }
    DeletedOneOfIt {
        en: "{items} was deleted.",
        zh_hant: "已刪除 {items}，",
    }
    DeletedPartOfIt {
        en: "{items} were deleted.",
        zh_hant: "已刪除 {items}，",
    }
    OneIsLeft {
        en: "{items} is still on the host.",
        zh_hant: "還有 {items}留在主機上。",
    }
    SomeAreLeft {
        en: "{items} are still on the host.",
        zh_hant: "還有 {items}留在主機上。",
    }
    OnlyFolderIsLeft {
        en: "Only the empty folder is still on the host.",
        zh_hant: "只剩空的資料夾還在主機上。",
    }
    LeftIsUnknown {
        en: "Purrdr can’t tell how much is still on the host.",
        zh_hant: "不確定主機上還留著多少。",
    }
    ContinueDeleting {
        en: "Continue Deleting",
        zh_hant: "繼續刪除",
    }
    UploadedThese {
        en: "Uploaded {name}",
        zh_hant: "已上傳 {name}",
    }
    DownloadedThese {
        en: "Downloaded {name}",
        zh_hant: "已下載 {name}",
    }
    UploadedAndDownloaded {
        en: "Uploaded {name}, downloaded {count}",
        zh_hant: "已上傳 {name}、下載 {count} 個",
    }
    OneNotUploaded {
        en: "1 File Wasn’t Uploaded",
        zh_hant: "1 個檔案沒有上傳",
    }
    OneNotDownloaded {
        en: "1 File Wasn’t Downloaded",
        zh_hant: "1 個檔案沒有下載",
    }
    ManyNotUploaded {
        en: "{count} Files Weren’t Uploaded",
        zh_hant: "{count} 個檔案沒有上傳",
    }
    ManyNotDownloaded {
        en: "{count} Files Weren’t Downloaded",
        zh_hant: "{count} 個檔案沒有下載",
    }
    OneOfNotUploaded {
        en: "1 of {total} Files Wasn’t Uploaded",
        zh_hant: "{total} 個檔案裡有 1 個沒有上傳",
    }
    OneOfNotDownloaded {
        en: "1 of {total} Files Wasn’t Downloaded",
        zh_hant: "{total} 個檔案裡有 1 個沒有下載",
    }
    SomeNotUploaded {
        en: "{count} of {total} Files Weren’t Uploaded",
        zh_hant: "{total} 個檔案裡有 {count} 個沒有上傳",
    }
    SomeNotDownloaded {
        en: "{count} of {total} Files Weren’t Downloaded",
        zh_hant: "{total} 個檔案裡有 {count} 個沒有下載",
    }
    WasNotReplaced {
        en: "“{name}” Wasn’t Replaced",
        zh_hant: "沒有取代「{name}」",
    }
    PartWasRemoved {
        en: "The incomplete file was removed. Try again.",
        zh_hant: "已刪除不完整的檔案。再試一次。",
    }
    TransfersNotFinished {
        en: "Didn’t Finish ({count})",
        zh_hant: "{count} 個項目沒有傳完",
    }
    ClearTransfers {
        en: "Clear",
        zh_hant: "清除",
    }
    ShowInFileManager {
        en: "Show in File Manager",
        zh_hant: "在檔案管理員中顯示",
    }
    LeftOutItems {
        en: "Left out: {count}",
        zh_hant: "有 {count} 個項目沒有包含",
    }
    WasUploaded {
        en: "Uploaded",
        zh_hant: "已上傳",
    }
    WasDownloaded {
        en: "Downloaded",
        zh_hant: "已下載",
    }
    AskToSendManyOverRelay {
        en: "Send {count} Items Through the Relay?",
        zh_hant: "要經中繼傳送 {count} 個項目嗎？",
    }
    SendOverRelayTold {
        en: "It’s {size}. Sending it through the relay uses part of your Cloudflare account’s free quota.",
        zh_hant: "大小為 {size}。經中繼傳送會用掉一部分你 Cloudflare 帳號的免費額度。",
    }
    SendUnknownOverRelayTold {
        en: "Its size isn’t known until it’s sent. Sending it through the relay uses part of your Cloudflare account’s free quota.",
        zh_hant: "傳送前無法得知大小。經中繼傳送會用掉一部分你 Cloudflare 帳號的免費額度。",
    }
    FilesStillTransferring {
        en: "Files Are Still Transferring ({count})",
        zh_hant: "還有 {count} 個檔案正在傳輸",
    }
    FilesStillTransferringTold {
        en: "They can continue in the background after the window closes, or you can cancel the unfinished ones.",
        zh_hant: "關閉視窗後可以在背景繼續傳，或取消還沒完成的檔案。",
    }
    CancellingLeavesAPart {
        en: "If you cancel, part of a folder may stay on the host.",
        zh_hant: "取消的話，資料夾可能有一部分留在主機上。",
    }
    ContinueInBackground {
        en: "Continue in Background",
        zh_hant: "在背景繼續",
    }
    CancelTransfers {
        en: "Cancel Transfers",
        zh_hant: "取消傳輸",
    }
    QuittingStopsTransfers {
        en: "Quitting Purrdr Stops the Transfers",
        zh_hant: "結束 Purrdr 會中斷傳輸",
    }
    QuittingStopsTransfersTold {
        en: "Files not finished: {count}. Unfinished files aren’t kept on the host or this computer.",
        zh_hant: "還有 {count} 個檔案沒傳完。沒傳完的檔案不會留在主機或這台電腦上。",
    }
    QuittingLeavesAPart {
        en: "Items not finished: {count}. Unfinished files aren’t kept, but part of a folder may stay on the host.",
        zh_hant: "還有 {count} 個項目沒傳完。沒傳完的檔案不會保留，但資料夾可能有一部分留在主機上。",
    }
    QuitAndStop {
        en: "Quit and Stop",
        zh_hant: "結束並中斷",
    }
    DropToUpload {
        en: "Drop to upload {count} items to “{name}”",
        zh_hant: "放開後上傳 {count} 個項目到「{name}」",
    }
    DropOneToUpload {
        en: "Drop to upload 1 item to “{name}”",
        zh_hant: "放開後上傳 1 個項目到「{name}」",
    }
    ChooseWhereToSave {
        en: "Choose",
        zh_hant: "選擇",
    }
    ChooseFilesToUpload {
        en: "Upload",
        zh_hant: "上傳",
    }
    OpenPageInBrowser {
        en: "Open “{name}” in Your Browser?",
        zh_hant: "要用瀏覽器打開「{name}」嗎？",
    }
    OpenPageInBrowserOffMac {
        en: "Open “{name}” in Your Browser?",
        zh_hant: "要用瀏覽器開啟「{name}」嗎？",
    }
    LookAtPageTold {
        en: "It may connect to other websites when it is shown. Only look at it if you trust it.",
        zh_hant: "顯示時可能連到外部網站。只查看你信任的內容。",
    }
    OpenPageInBrowserTold {
        en: "Pages can run code and connect to the internet. Open it only if you trust it.",
        zh_hant: "網頁可以執行程式並連到網路。信任它的來源才打開。",
    }
    OpenPageInBrowserToldOffMac {
        en: "Pages can run code and connect to the internet. Open it only if you trust it.",
        zh_hant: "網頁可以執行程式並連到網路。信任它的來源才開啟。",
    }
    OpenInBrowser {
        en: "Open in Browser",
        zh_hant: "用瀏覽器打開",
    }
    OpenInBrowserOffMac {
        en: "Open in Browser",
        zh_hant: "用瀏覽器開啟",
    }
    CannotOpenProgram {
        en: "“{name}” Can Only Be Saved",
        zh_hant: "「{name}」只能存檔",
    }
    CannotOpenProgramTold {
        en: "Programs from the host aren’t opened directly. Download it, check it, then open it yourself.",
        zh_hant: "從主機拿到的程式不會直接打開。下載後確認沒問題，再自己打開。",
    }
    CannotOpenProgramToldOffMac {
        en: "Programs from the host aren’t opened directly. Download it, check it, then open it yourself.",
        zh_hant: "從主機拿到的程式不會直接開啟。下載後確認沒問題，再自己開啟。",
    }
    CannotOpenUnknownTold {
        en: "Purrdr doesn’t recognize this kind of file, so it can only be saved. Download it and check it before you use it.",
        zh_hant: "Purrdr 不認得這種檔案，只能存檔。下載後先確認沒問題再使用。",
    }
    EditedName {
        en: "{name} — Edited",
        zh_hant: "{name}（已編輯）",
    }
    EditedInMenu {
        en: "{name} — Edited",
        zh_hant: "{name} — 已編輯",
    }
    FileFolderOnHost {
        en: "{host} · {folder}",
        zh_hant: "{host} · {folder}",
    }
    FileFormat {
        en: "UTF-8 · {ending} line endings · {size}",
        zh_hant: "UTF-8 · 換行 {ending} · {size}",
    }
    MixedEndings {
        en: "mixed",
        zh_hant: "混用",
    }
    FileContents {
        en: "Contents of {name}",
        zh_hant: "「{name}」的內容",
    }
    OpeningFile {
        en: "Opening…",
        zh_hant: "正在打開…",
    }
    HostFileWasChanged {
        en: "“{name}” Was Changed on the Host",
        zh_hant: "主機上的「{name}」已經被改過",
    }
    HostFileWasChangedTold {
        en: "This file was changed on the host while you were editing. Your changes haven’t been saved.",
        zh_hant: "你編輯的時候，主機上的這個檔案被改過了。你的修改還沒有儲存。",
    }
    SaveTextAsEllipsis {
        en: "Save As…",
        zh_hant: "另存…",
    }
    SaveAsTitle {
        en: "Save As",
        zh_hant: "另存",
    }
    ReloadEllipsis {
        en: "Reload…",
        zh_hant: "重新載入…",
    }
    AskToSaveChanges {
        en: "Save Changes to “{name}”?",
        zh_hant: "要儲存「{name}」的修改嗎？",
    }
    AskToSaveChangesTold {
        en: "Your changes will be lost if you don’t save them.",
        zh_hant: "不儲存的話，修改會不見。",
    }
    DontSave {
        en: "Don’t Save",
        zh_hant: "不儲存",
    }
    AskToDiscardAndReload {
        en: "Reload and Discard Your Changes?",
        zh_hant: "要重新載入並捨棄你的修改嗎？",
    }
    AskToDiscardAndReloadTold {
        en: "Your changes are replaced with what’s on the host now.",
        zh_hant: "你的修改會被主機上現在的內容取代。",
    }
    CannotEdit {
        en: "Can’t Edit “{name}”",
        zh_hant: "無法編輯「{name}」",
    }
    TooLargeToEdit {
        en: "This file is over 1 MB, so you can only download it.",
        zh_hant: "這個檔案超過 1 MB，只能下載。",
    }
    TooLargeToEditAt {
        en: "This file is {size}. Files over 1 MB can only be downloaded.",
        zh_hant: "這個檔案有 {size}。超過 1 MB 的檔案只能下載。",
    }
    NotTextToEdit {
        en: "This file isn’t plain text, so you can only download it.",
        zh_hant: "這個檔案不是純文字，只能下載。",
    }
    FileNotSaved {
        en: "“{name}” Wasn’t Saved",
        zh_hant: "沒有儲存「{name}」",
    }
    FileNotSavedTold {
        en: "The file on the host hasn’t changed. Your edits are still in this window.",
        zh_hant: "主機上的檔案沒有變，你的修改還在這個視窗。",
    }
    NotSureItWasSaved {
        en: "Not Sure It Was Saved",
        zh_hant: "不確定有沒有存好",
    }
    NotSureItWasSavedTold {
        en: "Check what’s on the host before saving again.",
        zh_hant: "先比對主機上的內容，再決定要不要再存一次。",
    }
    OfflineCannotSave {
        en: "{name} Is Offline, So You Can’t Save Now",
        zh_hant: "{name} 離線，現在不能儲存",
    }
    OfflineCannotSaveTold {
        en: "Keep editing, and save when you reconnect.",
        zh_hant: "可以繼續編輯，連上後再存。",
    }
    ReadOnlyCannotEdit {
        en: "This computer is paired as read-only and can’t change this file.",
        zh_hant: "這台電腦配對成唯讀，不能更改這個檔案。",
    }
    FileGoneWhileEditing {
        en: "“{name}” Is No Longer on the Host",
        zh_hant: "主機上已經沒有「{name}」",
    }
    FileGoneWhileEditingTold {
        en: "Choose Save As… to keep your changes.",
        zh_hant: "按「另存…」可以保留你的修改。",
    }
    UnsavedChanges {
        en: "You Have Unsaved Changes ({count})",
        zh_hant: "有 {count} 個檔案還沒儲存",
    }
    UnsavedChangesTold {
        en: "If you quit now, the changes will be lost.",
        zh_hant: "現在結束的話，修改會不見。",
    }
    ReviewChanges {
        en: "Go Back",
        zh_hant: "回去查看",
    }
    QuitWithoutSaving {
        en: "Quit Without Saving",
        zh_hant: "不儲存就結束",
    }
    LoginShell {
        en: "Login Shell",
        zh_hant: "登入 Shell",
    }
    OpenLoginShell {
        en: "Open Login Shell",
        zh_hant: "打開登入 Shell",
    }
    OpenLoginShellOffMac {
        en: "Open Login Shell",
        zh_hant: "開啟登入 Shell",
    }
    ShellNumbered {
        en: "Shell {number}",
        zh_hant: "Shell {number}",
    }
    ShellOnHost {
        en: "{shell} — {host}",
        zh_hant: "{shell} — {host}",
    }
    ShellKeepsRunning {
        en: "Login shell · Keeps running on the host after you close the window",
        zh_hant: "登入 Shell · 關閉視窗後會在主機上繼續執行",
    }
    EndShellEllipsis {
        en: "End Shell…",
        zh_hant: "結束 Shell…",
    }
    EndShell {
        en: "End Shell",
        zh_hant: "結束 Shell",
    }
    EndEllipsis {
        en: "End…",
        zh_hant: "結束…",
    }
    OpenShells {
        en: "Open Shells",
        zh_hant: "開著的 Shell",
    }
    ShellHasWindow {
        en: "Window open · Started {time}",
        zh_hant: "視窗已打開 · {time} 開始",
    }
    ShellIsRunning {
        en: "Running on the host · Started {time}",
        zh_hant: "在主機上執行中 · {time} 開始",
    }
    ShowShellWindow {
        en: "Show Window",
        zh_hant: "顯示視窗",
    }
    ReconnectShell {
        en: "Reconnect",
        zh_hant: "接回",
    }
    ShellsListedTold {
        en: "Only shells opened from this computer are listed, up to 3. Closing a window just leaves the shell running on the host.",
        zh_hant: "只列出這台電腦開的 Shell，最多 3 個。關閉視窗只是離開，Shell 會留在主機上。",
    }
    NoOpenShells {
        en: "No shells are open.",
        zh_hant: "沒有開著的 Shell。",
    }
    OpenShell {
        en: "Open Shell",
        zh_hant: "開啟 Shell",
    }
    OpenNewShell {
        en: "Open New Shell",
        zh_hant: "開新的 Shell",
    }
    ShellsNotThroughRelay {
        en: "Login Shell Isn’t Available Through the Relay",
        zh_hant: "經中繼不能使用登入 Shell",
    }
    ShellsNotThroughRelayTold {
        en: "This computer reaches {name} through the relay. Connect on the same network, or with HTTPS or SSH, to use it.",
        zh_hant: "這台電腦目前經中繼連線到 {name}。在同一個網路，或用 HTTPS、SSH 連線就能使用。",
    }
    SeeConnections {
        en: "See Connections",
        zh_hant: "看連線方式",
    }
    ShellsNeedFullPairing {
        en: "Paired as read-only. To use it, pair again without choosing read-only.",
        zh_hant: "這台電腦配對成唯讀。要使用，請重新配對，不要選唯讀。",
    }
    ShellsReadOnly {
        en: "This Computer Is Paired as Read-Only and Can’t Use the Login Shell",
        zh_hant: "這台電腦配對成唯讀，不能使用登入 Shell",
    }
    ShellsReadOnlyTold {
        en: "To use it, pair again on {name} without choosing read-only.",
        zh_hant: "要使用，請在 {name} 重新配對，不要選唯讀。",
    }
    UpdateToUseShells {
        en: "Update the Host Service to Use the Login Shell",
        zh_hant: "更新主機服務才能使用登入 Shell",
    }
    TooManyShells {
        en: "3 Shells Are Already Open",
        zh_hant: "已經開了 3 個 Shell",
    }
    TooManyShellsTold {
        en: "End one of them to open another.",
        zh_hant: "結束其中一個，才能再開新的。",
    }
    SeeOpenShells {
        en: "See Open Shells",
        zh_hant: "看開著的 Shell",
    }
    ShellReconnecting {
        en: "Reconnecting… · The shell is still running on the host",
        zh_hant: "正在重新連線… · Shell 還在主機上執行",
    }
    ShellHasEnded {
        en: "The terminal session has ended.",
        zh_hant: "終端機已結束。",
    }
    ShellEndedIdle {
        en: "The host ended this shell because no one used it for a day.",
        zh_hant: "一天沒有人使用，主機結束了這個 Shell。",
    }
    ShellEndedByHost {
        en: "The host restarted, so this shell ended.",
        zh_hant: "主機重新啟動，這個 Shell 已經結束。",
    }
    ShellEndedRevoked {
        en: "The host removed this computer, so this shell ended.",
        zh_hant: "主機移除了這台電腦，這個 Shell 已經結束。",
    }
    AskToEndShell {
        en: "End “{name}”?",
        zh_hant: "要結束「{name}」嗎？",
    }
    AskToEndShellTold {
        en: "Programs running in it will stop, and anything unsaved is lost.",
        zh_hant: "裡面正在執行的程式會停止，沒有儲存的內容會不見。",
    }
    ShellGoesOn {
        en: "The Shell Keeps Running on the Host",
        zh_hant: "Shell 會在主機上繼續執行",
    }
    ShellGoesOnTold {
        en: "Reconnect later from the File menu or the host’s settings. To stop it, choose End Shell.",
        zh_hant: "之後可以從「檔案」選單或主機的設定接回。要停止，請按「結束 Shell…」。",
    }
    ShellNotEnded {
        en: "The shell wasn’t ended. {reason}.",
        zh_hant: "沒有結束 Shell。{reason}。",
    }
    ShellsNotRead {
        en: "Couldn’t read the open shells. {reason}.",
        zh_hant: "讀不到開著的 Shell。{reason}。",
    }
    FilesOn {
        en: "On",
        zh_hant: "開啟",
    }
    FilesOff {
        en: "Off",
        zh_hant: "關閉",
    }
    ShellUnavailable {
        en: "Unavailable",
        zh_hant: "不能使用",
    }
    OneAllowedFolder {
        en: "1 allowed folder",
        zh_hant: "1 個允許的資料夾",
    }
    AllowedFoldersCount {
        en: "{count} allowed folders",
        zh_hant: "{count} 個允許的資料夾",
    }
    ShellsOpenCount {
        en: "{count} open",
        zh_hant: "{count} 個開著",
    }
    TerminalHeading {
        en: "Terminal",
        zh_hant: "終端機",
    }
    TerminalTextSize {
        en: "Text Size",
        zh_hant: "文字大小",
    }
    TerminalTextSizeTold {
        en: "Used by chat terminals and login shells. Doesn’t affect conversations.",
        zh_hant: "聊天的終端機與登入 Shell 共用，不影響對話。",
    }
    TerminalPoints {
        en: "{count} pt",
        zh_hant: "{count} 點",
    }
    DefaultSize {
        en: "Default",
        zh_hant: "預設",
    }
    TerminalColorsHeading {
        en: "Terminal Colors",
        zh_hant: "終端機配色",
    }
    TerminalColorsEllipsis {
        en: "Terminal Colors…",
        zh_hant: "終端機配色…",
    }
    LightTerminal {
        en: "Light",
        zh_hant: "淺色",
    }
    ShowStatusBar {
        en: "Show Claude Code Status Bar",
        zh_hant: "顯示 Claude Code 狀態列",
    }
    ShowStatusBarTold {
        en: "The lines Claude Code draws at the bottom of the terminal.",
        zh_hant: "Claude Code 畫在終端機最下面的那幾行。",
    }
    StatusBarHostTooOld {
        en: "The host service on {name} is too old, so it’s shown as is.",
        zh_hant: "{name} 的主機服務太舊，會照原樣顯示。",
    }
    BiggerTerminalText {
        en: "Make Terminal Text Bigger",
        zh_hant: "放大終端機文字",
    }
    SmallerTerminalText {
        en: "Make Terminal Text Smaller",
        zh_hant: "縮小終端機文字",
    }
    DefaultTerminalSize {
        en: "Default Terminal Size",
        zh_hant: "終端機預設大小",
    }
    TerminalPreview {
        en: "Terminal preview",
        zh_hant: "終端機預覽",
    }
    PreviewDates {
        en: "Test dates across years …",
        zh_hant: "測試 跨年日期 …",
    }
    PreviewNotes {
        en: "Test notes with commas …",
        zh_hant: "測試 含逗號的備註 …",
    }
    PreviewPassed {
        en: "passed",
        zh_hant: "通過",
    }
    PreviewAllPassed {
        en: "All 2 tests passed",
        zh_hant: "2 個測試全部通過",
    }
    AskToSendOverRelay {
        en: "Send “{name}” Through the Relay?",
        zh_hant: "要經中繼傳送「{name}」嗎？",
    }
    OnTheHost {
        en: "On the Host",
        zh_hant: "主機上的",
    }
    ToBeUploaded {
        en: "To Upload",
        zh_hant: "要上傳的",
    }
    TryTheseAgain {
        en: "Try These {count} Again",
        zh_hant: "重試這 {count} 個",
    }
    TextSaved {
        en: "Saved.",
        zh_hant: "已儲存。",
    }
    SavedAsNew {
        en: "Saved as “{name}”",
        zh_hant: "已另存為「{name}」",
    }
    NowEditingTheNew {
        en: "You’re now editing the new file.",
        zh_hant: "接下來編輯的是新檔案。",
    }
    CheckWhatIsThere {
        en: "Check the Host",
        zh_hant: "檢查主機上的內容",
    }
    UploadLeftNothing {
        en: "The upload was interrupted. No files were left on the host.",
        zh_hant: "上傳中斷了，主機上沒有留下任何檔案。",
    }
    UploadMayLeaveAPart {
        en: "The upload was interrupted. Part of the folder may be left on the host.",
        zh_hant: "上傳中斷了，資料夾可能有一部分留在主機上。",
    }
    NotSentTwice {
        en: "Purrdr won’t resend anything that may have finished. Check the folder on the host first.",
        zh_hant: "可能已經傳完的，Purrdr 不會再傳一次。請先看看主機上的資料夾。",
    }
    FileSavedAs {
        en: "A file with this name exists, so it was saved as “{name}”.",
        zh_hant: "已有同名的檔案，所以存成「{name}」。",
    }
    FolderSavedAs {
        en: "A folder with this name exists, so it was saved as “{name}”.",
        zh_hant: "已有同名的資料夾，所以存成「{name}」。",
    }
    TooLargeForRelay {
        en: "“{name}” Is Too Large for the Relay",
        zh_hant: "「{name}」太大，無法經中繼傳送",
    }
    TooLargeForRelayTold {
        en: "It’s {size}. Files over {limit} can’t go through the relay. Connect directly (HTTPS or SSH) and try again.",
        zh_hant: "大小為 {size}。超過 {limit} 的檔案無法經中繼傳輸，請改用直接連線（HTTPS 或 SSH）再試。",
    }
    TooLargeToTransfer {
        en: "“{name}” Is Too Large",
        zh_hant: "「{name}」太大",
    }
    TooLargeToTransferTold {
        en: "It’s {size}. Each file can be up to {limit}.",
        zh_hant: "大小為 {size}。每個檔案最多 {limit}。",
    }
    ManyTooLarge {
        en: "{count} Files Are Too Large",
        zh_hant: "{count} 個檔案太大",
    }
    MovingItemsTo {
        en: "Moving {count} items to “{name}”…",
        zh_hant: "正在移動 {count} 個項目到「{name}」…",
    }
    CopyingItemsTo {
        en: "Copying {count} items to “{name}”…",
        zh_hant: "正在拷貝 {count} 個項目到「{name}」…",
    }
    MayManageThese {
        en: "Purrdr can manage files in these folders",
        zh_hant: "Purrdr 可以管理這些資料夾裡的檔案",
    }
    NewFolderName {
        en: "New folder name",
        zh_hant: "新資料夾的名稱",
    }
    PrivateAndLater {
        en: "Keys, passwords and other private files are never shown. You can turn this off later in the host’s settings.",
        zh_hant: "金鑰、密碼等私密檔案一律不會顯示。之後可以在這台主機的設定關閉。",
    }
    LoadingPicture {
        en: "Loading image",
        zh_hant: "正在載入圖片",
    }
    UsesQuotaOverRelay {
        en: "Uses Cloudflare quota through the relay.",
        zh_hant: "經中繼時會用到 Cloudflare 額度。",
    }
    CannotTellIfSaved {
        en: "Couldn’t check whether it can be saved.",
        zh_hant: "無法確認能不能儲存。",
    }
    PictureNotLoaded {
        en: "Couldn’t load the image.",
        zh_hant: "無法載入圖片。",
    }
    TooLargeToPreview {
        en: "Too large to preview here (over {size}).",
        zh_hant: "檔案太大，無法在這裡預覽（超過 {size}）。",
    }
    TooLargeToPreviewAt {
        en: "Too large to preview here ({size}).",
        zh_hant: "檔案太大，無法在這裡預覽（{size}）。",
    }
    FileIsGone {
        en: "This file is no longer on the host.",
        zh_hant: "主機上已沒有這個檔案。",
    }
    FileNotAllowed {
        en: "The host doesn’t allow Purrdr to read this location.",
        zh_hant: "主機不允許 Purrdr 讀取這個位置。",
    }
    UpdateToSeePictures {
        en: "Update the host service to see images. Run this on the host:",
        zh_hant: "更新主機服務後，才能看圖片。在主機執行：",
    }
    PictureWithoutWords {
        en: "Image without a description",
        zh_hant: "沒有說明文字的圖片",
    }
    OutsidePicture {
        en: "External image, not loaded",
        zh_hant: "外部圖片，沒有載入",
    }
    OutsidePictureWhy {
        en: "External image, not loaded. Loading it would tell the site you opened it.",
        zh_hant: "外部圖片，沒有載入。載入會讓對方知道你打開了。",
    }
    PictureNamed {
        en: "Image: {name}",
        zh_hant: "圖片：{name}",
    }
    PictureRead {
        en: "Read",
        zh_hant: "讀取",
    }
    PictureCaptured {
        en: "Captured",
        zh_hant: "擷取",
    }
    PictureGenerated {
        en: "Generated",
        zh_hant: "產生",
    }
    PictureReadNamed {
        en: "Read: {name}",
        zh_hant: "讀取：{name}",
    }
    PictureCapturedNamed {
        en: "Captured: {name}",
        zh_hant: "擷取：{name}",
    }
    PictureGeneratedNamed {
        en: "Generated: {name}",
        zh_hant: "產生：{name}",
    }
    OpenPicture {
        en: "View {name}",
        zh_hant: "放大檢視 {name}",
    }
    PreviousPicture {
        en: "Previous Image",
        zh_hant: "上一張圖片",
    }
    NextPicture {
        en: "Next Image",
        zh_hant: "下一張圖片",
    }
    ZoomIn {
        en: "Zoom In",
        zh_hant: "放大",
    }
    ZoomOut {
        en: "Zoom Out",
        zh_hant: "縮小",
    }
    PlaceAmong {
        en: "{number} of {count}",
        zh_hant: "第 {number} 張，共 {count} 張",
    }
    CloseViewer {
        en: "Close",
        zh_hant: "關閉",
    }
    SaveFileAsEllipsis {
        en: "Save As…",
        zh_hant: "儲存為…",
    }
    SaveNamed {
        en: "Save {name}",
        zh_hant: "儲存 {name}",
    }
    SaveNamedOffMac {
        en: "Save {name}",
        zh_hant: "另存 {name}",
    }
    Open {
        en: "Open",
        zh_hant: "打開",
    }
    OpenEllipsis {
        en: "Open…",
        zh_hant: "打開…",
    }
    OpenEllipsisOffMac {
        en: "Open…",
        zh_hant: "開啟…",
    }
    OpenFileNamed {
        en: "Open {name}",
        zh_hant: "打開 {name}",
    }
    OpenFileNamedOffMac {
        en: "Open {name}",
        zh_hant: "開啟 {name}",
    }
    OpenInBrowserEllipsis {
        en: "Open in Browser…",
        zh_hant: "用瀏覽器打開…",
    }
    OpenInBrowserEllipsisOffMac {
        en: "Open in Browser…",
        zh_hant: "用瀏覽器開啟…",
    }
    MoreForFile {
        en: "More for {name}",
        zh_hant: "{name} 的其他動作",
    }
    CopyContent {
        en: "Copy Content",
        zh_hant: "拷貝內容",
    }
    TooLargeToCopy {
        en: "Too large ({size}). Save it instead",
        zh_hant: "檔案太大（{size}），請先儲存",
    }
    NotATextFile {
        en: "Not a text file",
        zh_hant: "不是文字檔",
    }
    NothingCopied {
        en: "Nothing Was Copied",
        zh_hant: "沒有拷貝",
    }
    KindPdf {
        en: "PDF",
        zh_hant: "PDF 文件",
    }
    KindPicture {
        en: "Image",
        zh_hant: "圖片",
    }
    KindVideo {
        en: "Video",
        zh_hant: "影片",
    }
    KindAudio {
        en: "Audio",
        zh_hant: "聲音",
    }
    KindWebPage {
        en: "Web page",
        zh_hant: "網頁",
    }
    KindText {
        en: "Text",
        zh_hant: "文字",
    }
    KindTable {
        en: "Table",
        zh_hant: "表格",
    }
    KindDocument {
        en: "Document",
        zh_hant: "文件",
    }
    KindProgram {
        en: "Program",
        zh_hant: "程式",
    }
    KindArchive {
        en: "Archive",
        zh_hant: "壓縮檔",
    }
    KindFile {
        en: "File",
        zh_hant: "檔案",
    }
    OnlySaved {
        en: "Can be saved, not opened",
        zh_hant: "只能存檔，不能直接打開",
    }
    OnlySavedOffMac {
        en: "Can be saved, not opened",
        zh_hant: "只能存檔，不能直接開啟",
    }
    NoPreviewHere {
        en: "This format can’t be previewed here",
        zh_hant: "無法在這裡預覽這種格式",
    }
    UsesQuota {
        en: "Uses Cloudflare quota",
        zh_hant: "會用到 Cloudflare 額度",
    }
    FileProgress {
        en: "{percent}% of {size}",
        zh_hant: "{percent}%，共 {size}",
    }
    DownloadCutOff {
        en: "The download didn’t finish. The connection dropped.",
        zh_hant: "沒有下載完成，連線中斷了。",
    }
    DownloadFailed {
        en: "The download didn’t finish.",
        zh_hant: "沒有下載完成。",
    }
    TooLargeToDownload {
        en: "Too large to download here (over {size}).",
        zh_hant: "檔案太大，無法從這裡下載（超過 {size}）。",
    }
    TooLargeToDownloadAt {
        en: "This file is {size}, too large to download here (over {limit}).",
        zh_hant: "檔案有 {size}，太大而無法從這裡下載（超過 {limit}）。",
    }
    FileJustChanged {
        en: "The file just changed on the host. No partial file was kept.",
        zh_hant: "主機上的檔案剛剛變更過，沒有留下半個檔案。",
    }
    DownloadAgain {
        en: "Download Again",
        zh_hant: "重新下載",
    }
    NotAFile {
        en: "This isn’t a file.",
        zh_hant: "這不是檔案。",
    }
    NotSavedHere {
        en: "Couldn’t save it on this computer.",
        zh_hant: "無法存到這台電腦。",
    }
    UnusableNameHere {
        en: "This computer can’t use this file name. Rename the file on the host, then download it from Files.",
        zh_hant: "這台電腦不能用這個檔名。請先在主機上改名，再到「檔案」下載。",
    }
    AskAboutQuotaAgain {
        en: "The connection now goes through the relay, so nothing was downloaded. Try again to confirm using Cloudflare quota.",
        zh_hant: "現在改經中繼連線，所以沒有下載。再試一次就能確認要用 Cloudflare 額度。",
    }
    IsAProgram {
        en: "This is a program, so it can only be saved.",
        zh_hant: "這是程式，只能存檔，不能直接打開。",
    }
    IsAProgramOffMac {
        en: "This is a program, so it can only be saved.",
        zh_hant: "這是程式，只能存檔，不能直接開啟。",
    }
    IsNotRecognized {
        en: "Purrdr doesn’t recognize this kind of file, so it can only be saved.",
        zh_hant: "Purrdr 不認得這種檔案，只能存檔。",
    }
    UpdateToOpenFiles {
        en: "Update the host service to open it. Run purrdr update on the host.",
        zh_hant: "更新主機服務後才能打開。在主機執行 purrdr update。",
    }
    UpdateToOpenFilesOffMac {
        en: "Update the host service to open it. Run purrdr update on the host.",
        zh_hant: "更新主機服務後才能開啟。在主機執行 purrdr update。",
    }
    FileSaved {
        en: "Saved",
        zh_hant: "已儲存",
    }
    FileCopied {
        en: "Copied",
        zh_hant: "已拷貝",
    }
    AskToOpenWebPage {
        en: "Open “{name}” in Your Browser?",
        zh_hant: "要用瀏覽器打開「{name}」嗎？",
    }
    WhatWebPagesDo {
        en: "The agent made this web page. It will run in your browser and may connect to other websites. Only open it if you trust it.",
        zh_hant: "這是 Agent 產生的網頁。打開後會在瀏覽器執行，也可能連到外部網站。只打開你信任的內容。",
    }
    WhatWebPagesDoOffMac {
        en: "The agent made this web page. It will run in your browser and may connect to other websites. Only open it if you trust it.",
        zh_hant: "這是 Agent 產生的網頁。開啟後會在瀏覽器執行，也可能連到外部網站。只開啟你信任的內容。",
    }
    AskToLookAtWebPage {
        en: "Show “{name}” in Quick Look?",
        zh_hant: "要快速查看「{name}」嗎？",
    }
    WhatWebPagesShow {
        en: "The agent made this web page. It may connect to other websites when it is shown. Only look at it if you trust it.",
        zh_hant: "這是 Agent 產生的網頁。顯示時可能連到外部網站。只查看你信任的內容。",
    }
    AskToDownload {
        en: "Download “{name}” ({size})?",
        zh_hant: "要下載「{name}」（{size}）嗎？",
    }
    Find {
        en: "Find",
        zh_hant: "尋找",
    }
    FindEllipsis {
        en: "Find…",
        zh_hant: "尋找…",
    }
    FindInChatEllipsis {
        en: "Find in Conversation…",
        zh_hant: "在對話裡尋找…",
    }
    FindNext {
        en: "Find Next",
        zh_hant: "找下一個",
    }
    FindPrevious {
        en: "Find Previous",
        zh_hant: "找上一個",
    }
    FindDone {
        en: "Done",
        zh_hant: "完成",
    }
    FoundAt {
        en: "{number} of {count}",
        zh_hant: "{number} / {count} 筆",
    }
    FoundSoFar {
        en: "{number} of {count} so far",
        zh_hant: "{number} / {count}，還在找",
    }
    NothingFound {
        en: "No results",
        zh_hant: "沒有結果",
    }
    NothingFoundFor {
        en: "No Results for “{text}”",
        zh_hant: "找不到「{text}」",
    }
    WholeChatWasSearched {
        en: "The whole conversation was searched. Try another word.",
        zh_hant: "整段對話都找過了。換一個字再試。",
    }
    LookingFurtherBack {
        en: "Searching earlier messages: back to {day}",
        zh_hant: "正在找較早的訊息：已經找到 {day}",
    }
    LookingForEarlier {
        en: "Searching earlier messages",
        zh_hant: "正在找較早的訊息",
    }
    StopLooking {
        en: "Stop",
        zh_hant: "停止",
    }
    OnlyLookedBackTo {
        en: "Searched back to {day}. Earlier messages weren’t searched.",
        zh_hant: "只找到 {day}。更早的訊息還沒找。",
    }
    OnlyPartWasSearched {
        en: "Earlier messages weren’t searched.",
        zh_hant: "更早的訊息還沒找。",
    }
    KeepLooking {
        en: "Keep Searching",
        zh_hant: "繼續找",
    }
    LargerText {
        en: "Make Text Bigger",
        zh_hant: "放大對話文字",
    }
    SmallerText {
        en: "Make Text Smaller",
        zh_hant: "縮小對話文字",
    }
    DefaultTextSize {
        en: "Default Size",
        zh_hant: "預設大小",
    }
    NameHasNoWorkingTool {
        en: "No working tool on {name}",
        zh_hant: "{name} 沒有能用的工具",
    }
    NoWorkingToolHelp {
        en: "Get one tool working first, and your chats will appear here.",
        zh_hant: "先讓一個工具能用，聊天就會出現在這裡。",
    }
    SourceNotRunning {
        en: "{name} isn’t running. Open it on the host to get new messages.",
        zh_hant: "{name} 沒在執行。在主機上打開 {name}，就會繼續收到新訊息。",
    }
    SourceNeedsPairing {
        en: "{name} needs to be paired again on the host before new messages can arrive.",
        zh_hant: "{name} 需要重新配對。在主機上重新配對後，就會繼續收到新訊息。",
    }
    SourceTooOld {
        en: "{name} is too old. Update it on the host to get new messages.",
        zh_hant: "{name} 的版本太舊。在主機上更新 {name}，就會繼續收到新訊息。",
    }
    SourceUnclear {
        en: "Can’t tell whether {name} is working. This chat may be out of date.",
        zh_hant: "無法確認 {name} 的狀態，這個聊天可能不是最新的。",
    }
    ReadOnlyInSource {
        en: "What’s said in this chat can only be read in {name}.",
        zh_hant: "這個聊天的內容只能在 {name} 裡看。",
    }
    SourceToSend {
        en: "{name} isn’t running. Open it on the host to keep chatting.",
        zh_hant: "{name} 沒在執行。在主機上打開 {name}，就能繼續傳送。",
    }
    PairSourceToSend {
        en: "Pair {name} again on the host to keep chatting.",
        zh_hant: "在主機上重新配對 {name}，就能繼續傳送。",
    }
    UpdateSourceToSend {
        en: "Update {name} on the host to keep chatting.",
        zh_hant: "在主機上更新 {name}，就能繼續傳送。",
    }
    SourceUnclearToSend {
        en: "Can’t send right now because {name}’s status is unknown.",
        zh_hant: "無法確認 {name} 的狀態，暫時不能傳送。",
    }
    NotOfferedToSend {
        en: "This chat doesn’t take messages from here.",
        zh_hant: "這個聊天不能從這裡傳訊息。",
    }
    NotSentSource {
        en: "Not sent. The tool this chat runs in isn’t available on the host.",
        zh_hant: "沒有送出。主機上執行這個聊天的工具目前不能用。",
    }
    SourceToAnswer {
        en: "You can answer once {name} is working on the host again.",
        zh_hant: "主機上的 {name} 恢復後，就能在這裡回答。",
    }
    NotTakenStaysHere {
        en: "What you wrote is still in the message field.",
        zh_hant: "寫好的內容還在輸入框。",
    }
    GroupSeesThis {
        en: "Everyone in {name} will see this",
        zh_hant: "「{name}」整個群組都看得到",
    }
    GroupOfOneSeesThis {
        en: "This goes to the 1 bot in {name}. Everyone there will see it",
        zh_hant: "會傳給「{name}」的 1 個 Bot，整個群組都看得到",
    }
    GroupOfManySeesThis {
        en: "This goes to all {count} bots in {name}. Everyone there will see it",
        zh_hant: "會傳給「{name}」的 {count} 個 Bot，整個群組都看得到",
    }
    OneBot {
        en: "1 bot",
        zh_hant: "1 個 Bot",
    }
    BotCount {
        en: "{count} bots",
        zh_hant: "{count} 個 Bot",
    }
    AskToStopAgent {
        en: "Stop {name}?",
        zh_hant: "要停止 {name} 嗎？",
    }
    StoppingEndsMore {
        en: "This chat was started in {name}. If it has background work, that may stop too. Files that were already changed are kept.",
        zh_hant: "這個聊天是從 {name} 開的。如果有背景工作，可能也會一起停止。已經改過的檔案會留著。",
    }
    BackgroundStopsToo {
        en: "Background work may stop too.",
        zh_hant: "背景工作可能也會一起停下。",
    }
    StoppingWithBackground {
        en: "Stopping… Background work may stop too.",
        zh_hant: "正在停止… 背景工作可能也會一起停下。",
    }
    StoppingEndsThese {
        en: "This chat was started in {name}, so its background work may stop too: {work}. Files that were already changed are kept.",
        zh_hant: "這個聊天是從 {name} 開的，停止時背景工作可能也會一起停：{work}。已經改過的檔案會留著。",
    }
    TheseStoppedToo {
        en: "{work} stopped too.",
        zh_hant: "{work}也停了。",
    }
    MoreMayStillRun {
        en: "Other background work may still be running.",
        zh_hant: "其他背景工作可能還在執行。",
    }
    NoneSeenStopping {
        en: "No background work was seen stopping. It may still be running.",
        zh_hant: "沒有看到背景工作跟著停下，可能還在執行。",
    }
    CannotTellWhatStopped {
        en: "Purrdr can’t tell whether any background work stopped too.",
        zh_hant: "不確定背景工作有沒有一起停下。",
    }
    OneOtherBackgroundWork {
        en: "1 other background task",
        zh_hant: "1 件其他背景工作",
    }
    OtherBackgroundWorkCount {
        en: "{count} other background tasks",
        zh_hant: "{count} 件其他背景工作",
    }
    OneBackgroundCommand {
        en: "1 background command",
        zh_hant: "1 個背景指令",
    }
    BackgroundCommandCount {
        en: "{count} background commands",
        zh_hant: "{count} 個背景指令",
    }
    DoingCommand {
        en: "Running {name}",
        zh_hant: "正在執行 {name}",
    }
    DoingACommand {
        en: "Running a command",
        zh_hant: "正在執行指令",
    }
    DoingRead {
        en: "Reading {name}",
        zh_hant: "正在讀取 {name}",
    }
    DoingARead {
        en: "Reading a file",
        zh_hant: "正在讀取檔案",
    }
    DoingEdit {
        en: "Editing {name}",
        zh_hant: "正在修改 {name}",
    }
    DoingAnEdit {
        en: "Editing a file",
        zh_hant: "正在修改檔案",
    }
    DoingSearch {
        en: "Searching {name}",
        zh_hant: "正在搜尋 {name}",
    }
    DoingASearch {
        en: "Searching",
        zh_hant: "正在搜尋",
    }
    DoingFetch {
        en: "Opening {name}",
        zh_hant: "正在讀取 {name}",
    }
    DoingAFetch {
        en: "Opening a webpage",
        zh_hant: "正在讀取網頁",
    }
    DoingTool {
        en: "Using {name}",
        zh_hant: "正在使用 {name}",
    }
    OnlyInSource {
        en: "This can only be answered in {name}.",
        zh_hant: "這個只能在 {name} 回答。",
    }
    WaitingInSource {
        en: "The agent is waiting for you. Answer it in {name} on the host.",
        zh_hant: "Agent 在等你。請在主機上打開 {name} 回答。",
    }
    AnswerHandedOver {
        en: "{name} took your answer. The agent hasn’t reacted yet.",
        zh_hant: "{name} 已經收下你的回答，還沒看到 Agent 繼續。",
    }
    UnconfirmedInSource {
        en: "Purrdr can’t tell whether your answer arrived. Check in {name}. It won’t be sent again.",
        zh_hant: "無法確認你的回答有沒有送到。請到 {name} 看，Purrdr 不會再送一次。",
    }
    TooLateInSource {
        en: "The agent stopped waiting for an answer. Check in {name}.",
        zh_hant: "等太久了，Agent 不再等這個回答。請到 {name} 看。",
    }
    MoreChoicesInSource {
        en: "There are more choices in {name}.",
        zh_hant: "{name} 裡還有其他選擇。",
    }
    ShortenedInSource {
        en: "The host only sent part of this, so you can’t allow it here. See all of it in {name} before you decide.",
        zh_hant: "主機只傳來一部分內容，所以不能在這裡允許。請到 {name} 看完整內容，再決定要不要允許。",
    }
    ThisIsRemembered {
        en: "This choice is remembered, so you won’t be asked again.",
        zh_hant: "這個選擇會被記住，之後不再問你。",
    }
    UnclearInSource {
        en: "Purrdr can’t tell exactly what this request is for, so you can’t allow it here. Check in {name}.",
        zh_hant: "無法確認這個要求的完整內容，所以不能在這裡允許。請到 {name} 看。",
    }
    HidLettersInSource {
        en: "This has hidden characters, so you can’t see all of it here. Check in {name} before you answer.",
        zh_hant: "內容裡有看不見的字元，這裡看不到全部。請先到 {name} 看清楚再回答。",
    }
    DidNotStopInSource {
        en: "It didn’t stop. Try again, or check in {name}.",
        zh_hant: "沒有停下來。再試一次，或到 {name} 看看。",
    }
    NotSentNeedsAnswerInSource {
        en: "Not sent. The agent is waiting for an answer, or something is already typed there. Check in {name}.",
        zh_hant: "沒有送出。Agent 在等你回答，或那裡還有沒送出的字。到 {name} 看看。",
    }
    Ended {
        en: "Ended",
        zh_hant: "已結束",
    }
    TerminalFitsWindow {
        en: "The terminal is sized to fit this window. When you leave, {name} on the host goes back to its own size.",
        zh_hant: "打開時會依這個視窗調整大小；離開後，主機上的 {name} 會恢復原本的大小。",
    }
    TerminalHasHostSize {
        en: "This is the size {name} uses on the host.",
        zh_hant: "目前用的是主機上 {name} 的大小。",
    }
    FitThisWindow {
        en: "Fit This Window",
        zh_hant: "依這個視窗調整",
    }
    ChatIsGone {
        en: "This Chat Is No Longer There",
        zh_hant: "這個聊天已經不在了",
    }
    ChatIsGoneHelp {
        en: "It was closed on the host. Pick another chat from the list.",
        zh_hant: "它在主機上已經關閉。從列表選另一個聊天。",
    }
    AnotherAgent {
        en: "Another Agent",
        zh_hant: "另一個 Agent",
    }
    ToAnotherAgent {
        en: "To Another Agent",
        zh_hant: "交給另一個 Agent",
    }
    QuestionFor {
        en: "Question for {name}",
        zh_hant: "詢問 {name}",
    }
    QuestionForAnotherAgent {
        en: "Question for Another Agent",
        zh_hant: "詢問另一個 Agent",
    }
    HandedTo {
        en: "To {name}",
        zh_hant: "交給 {name}",
    }
    AndOthers {
        en: "{names}, and {count} others",
        zh_hant: "{names} 與另外 {count} 個",
    }
    MessageCount {
        en: "{count} messages",
        zh_hant: "{count} 則訊息",
    }
    NothingToReport {
        en: "Nothing to report",
        zh_hant: "沒有要回報的事",
    }
    CopyThisMessage {
        en: "Copy This Message",
        zh_hant: "拷貝這則訊息",
    }
    CopyAllMessages {
        en: "Copy All {count} Messages",
        zh_hant: "拷貝 {count} 則訊息",
    }
    AgentMessages {
        en: "Messages between agents",
        zh_hant: "Agent 之間的訊息",
    }
    SetUpOneTool {
        en: "Install and pair one to start agents.",
        zh_hant: "裝好並配對一個，才能開 Agent。",
    }
    ToolsNeedHostUpdate {
        en: "Update the host service to see the other tools.",
        zh_hant: "更新主機服務，才看得到其他工具。",
    }
    ToolPaired {
        en: "Paired",
        zh_hant: "已配對",
    }
    ToolNotPaired {
        en: "Not paired",
        zh_hant: "未配對",
    }
    ToolDoesNotRun {
        en: "Not running",
        zh_hant: "沒在執行",
    }
    ToolNeedsPairingAgain {
        en: "Needs pairing again",
        zh_hant: "要重新配對",
    }
    WhatAToolAdds {
        en: "Chats you start in {name} show up in the list with your other chats. This page updates by itself.",
        zh_hant: "在 {name} 裡開的聊天，會和其他聊天一起出現在列表。這一頁會自己更新。",
    }
    ToolWasThen {
        en: "It was “{status}” {time}. That may have changed.",
        zh_hant: "{time}是「{status}」，現在可能不同。",
    }
    CannotTellAboutTool {
        en: "Couldn’t Check {name}",
        zh_hant: "無法確認 {name} 的狀態",
    }
    ToolMayStillRun {
        en: "The host didn’t report {name}’s status. It may still be running fine.",
        zh_hant: "主機沒有回報 {name} 的狀態。它可能仍在正常執行。",
    }
    NoToolOnHost {
        en: "{name} Isn’t Installed on This Host",
        zh_hant: "這台主機沒有安裝 {name}",
    }
    InstallToolThere {
        en: "Install {name} on the host, then come back here to pair it.",
        zh_hant: "在主機上安裝 {name}，再回到這裡配對。",
    }
    ToolIsStopped {
        en: "{name} Isn’t Running",
        zh_hant: "{name} 沒在執行",
    }
    OpenToolThere {
        en: "Open {name} on the host. This page updates by itself.",
        zh_hant: "在主機上打開 {name}，這裡會自己更新。",
    }
    ToolLostPairing {
        en: "{name} Needs to Be Paired Again",
        zh_hant: "{name} 要重新配對",
    }
    PairToolAgain {
        en: "{name} no longer accepts the old pairing. Go through the steps again.",
        zh_hant: "{name} 不再接受原本的配對。請重新做一次配對的步驟。",
    }
    ToolIsTooOld {
        en: "{name} {version} Is Too Old",
        zh_hant: "{name} {version} 太舊",
    }
    UpdateToolThere {
        en: "Update {name} on the host. Its chats don’t show until you do.",
        zh_hant: "在主機上更新 {name}。更新前看不到 {name} 的聊天。",
    }
    CheckingTool {
        en: "Checking {name}…",
        zh_hant: "正在檢查 {name}…",
    }
    PairTool {
        en: "Pair {name}",
        zh_hant: "配對 {name}",
    }
    PairToolAgainEllipsis {
        en: "Pair Again…",
        zh_hant: "重新配對…",
    }
    MakePairingLinkOnMac {
        en: "Open {name} on this host, open a new terminal, paste this line, then press Return:",
        zh_hant: "在這台主機上打開 {name}，開一個新的終端機，貼上這行再按 Return：",
    }
    MakePairingLink {
        en: "Open {name} on this host, open a new terminal, paste this line, then press Enter:",
        zh_hant: "在這台主機上開啟 {name}，開一個新的終端機，貼上這行再按 Enter：",
    }
    CopyPairingLink {
        en: "Copy the link that appears.",
        zh_hant: "拷貝出現的連結。",
    }
    HandOverLinkOnMac {
        en: "In the same terminal, paste this line, press Return, then paste the link:",
        zh_hant: "在同一個終端機貼上這行，按 Return，再貼上剛才的連結：",
    }
    HandOverLink {
        en: "In the same terminal, paste this line, press Enter, then paste the link:",
        zh_hant: "在同一個終端機貼上這行，按 Enter，再貼上剛才的連結：",
    }
    PairingLinkIsAPassword {
        en: "This link works like a password, so don’t share it. Nothing shows on screen when you paste it, which is normal. Purrdr never receives the link.",
        zh_hant: "這條連結等於密碼，不要傳給別人。貼上時畫面不會顯示內容，這是正常的。Purrdr 不會收到這條連結。",
    }
    HostGivesNoCommands {
        en: "This host didn’t provide the commands for pairing {name}, so Purrdr doesn’t know them. Update the host service, then check again.",
        zh_hant: "這台主機沒有提供配對 {name} 的指令，所以 Purrdr 不知道要執行什麼。請更新主機服務，再重新檢查。",
    }
    PairingUpdatesPage {
        en: "This page updates by itself once {name} is paired.",
        zh_hant: "配對好之後，這一頁會自己更新。",
    }
    RelayServices {
        en: "Relay Services",
        zh_hant: "中繼服務",
    }
    RelayServiceTitle {
        en: "Relay Service",
        zh_hant: "中繼服務",
    }
    RelayUsage {
        en: "Relay Usage",
        zh_hant: "中繼用量",
    }
    ReadRelayUsageAgain {
        en: "Reload relay usage",
        zh_hant: "重新讀取中繼用量",
    }
    ReadingRelayUsage {
        en: "Loading relay usage…",
        zh_hant: "正在讀取中繼用量…",
    }
    FreeQuotaToday {
        en: "Free Quota Today",
        zh_hant: "今天的免費額度",
    }
    QuotaUsed {
        en: "About {used} of {total} messages · Resets at {name}",
        zh_hant: "約 {used} / {total} 則 · {name} 重設",
    }
    RelayNearlyUsed {
        en: "Your relay has used {name} of Cloudflare’s free daily limit.",
        zh_hant: "你的中繼已用掉 Cloudflare 免費每日額度的 {name}。",
    }
    RelayUsedUp {
        en: "Today’s free quota is used up. Connections may fail until it resets at {name}.",
        zh_hant: "已用滿今天的免費額度，{name} 重設前連線可能失敗。",
    }
    UsageByHost {
        en: "Today by Host",
        zh_hant: "今天各主機用了多少",
    }
    ApproximateNumbers {
        en: "Approximate",
        zh_hant: "約略數字",
    }
    MessagesUsed {
        en: "{count}",
        zh_hant: "{count} 則",
    }
    HostsNotCounted {
        en: "The total doesn’t include {name}.",
        zh_hant: "總數沒有算進 {name}。",
    }
    OnlyHostsHere {
        en: "Counts only the hosts on this computer.",
        zh_hant: "只計算這台電腦上的主機。",
    }
    RelayUsageNotUpdated {
        en: "Couldn’t Refresh Just Now. Showing the Last Result",
        zh_hant: "剛剛沒有更新成功，顯示的是上一次的結果",
    }
    RelayUsageNotRead {
        en: "Couldn’t Load Relay Usage by Host",
        zh_hant: "讀不到各主機的中繼用量",
    }
    HostServiceTooOld {
        en: "Host service too old",
        zh_hant: "主機服務太舊",
    }
    UsageMissing {
        en: "Couldn’t load",
        zh_hant: "讀不到",
    }
    NoRelayInUse {
        en: "No Relay",
        zh_hant: "沒有使用中繼",
    }
    NoRelayInUseNext {
        en: "Usage shows here after you set up a relay service.",
        zh_hant: "設定中繼服務後，用量會顯示在這裡。",
    }
    SetUpRelayEllipsis {
        en: "Set Up Relay…",
        zh_hant: "設定中繼…",
    }
    RelayUnsettled {
        en: "Purrdr Couldn’t Tell Whether the Relay Is Ready",
        zh_hant: "還不知道中繼有沒有設定好",
    }
    RelayUnsettledNext {
        en: "A new relay can take a few minutes to start working. Try again later. Nothing is set up twice.",
        zh_hant: "剛設定的中繼可能要幾分鐘才會生效。請晚一點再試一次，不會重複設定。",
    }
    NoHostOnRelay {
        en: "No Host on This Computer Uses This Relay",
        zh_hant: "這台電腦上沒有主機使用這個中繼",
    }
    NoHostOnRelayNext {
        en: "Usage shows here after a host has a relay connection.",
        zh_hant: "主機有中繼這種連線方式後，用量會顯示在這裡。",
    }
    NetworkTraffic {
        en: "Network Traffic",
        zh_hant: "網路流量",
    }
    TrafficHosts {
        en: "Hosts shown",
        zh_hant: "顯示的主機",
    }
    EveryHost {
        en: "All Hosts",
        zh_hant: "全部主機",
    }
    SevenDaysOfTraffic {
        en: "7 Days",
        zh_hant: "7 天",
    }
    ThirtyDaysOfTraffic {
        en: "30 Days",
        zh_hant: "30 天",
    }
    TrafficDays {
        en: "Period",
        zh_hant: "期間",
    }
    TrafficReceived {
        en: "Received",
        zh_hant: "收到",
    }
    TrafficSent {
        en: "Sent",
        zh_hant: "送出",
    }
    TrafficOfDay {
        en: "{name}, received {received}, sent {sent}",
        zh_hant: "{name}，收到 {received}，送出 {sent}",
    }
    NoTrafficYet {
        en: "Daily traffic shows up here after you connect to a host.",
        zh_hant: "連上主機後，這裡會出現每天的流量。",
    }
    TrafficSince {
        en: "Counting since {name}, on this computer only. Counts only the data Purrdr sends to and receives from your hosts, not update downloads.",
        zh_hant: "從 {name} 開始計算，只存在這台電腦。只計算 Purrdr 與你的主機之間傳送與接收的資料，不含下載更新。",
    }
    TrafficIsMessages {
        en: "Counts the messages themselves, without the extra data the network adds. Through a relay, that’s their encrypted size. Pairing and connection tests aren’t counted. Daily numbers are kept for 30 days.",
        zh_hant: "計算的是訊息本身的大小，不含網路傳輸額外的資料；經過中繼時是加密後的大小。配對與連線測試不計算。每日的數字保留 30 天。",
    }
    ResetTrafficEllipsis {
        en: "Reset Statistics…",
        zh_hant: "重設統計…",
    }
    AskToResetTraffic {
        en: "Reset Statistics?",
        zh_hant: "要重設統計嗎？",
    }
    WhatResettingTrafficDoes {
        en: "This clears all traffic recorded on this computer. You can’t undo this.",
        zh_hant: "這會清除這台電腦上記錄的所有流量，不能復原。",
    }
    ResetTraffic {
        en: "Reset",
        zh_hant: "重設",
    }
    RelayNotSetUp {
        en: "Not Set Up",
        zh_hant: "還沒設定",
    }
    WhatRelayDoes {
        en: "Uses your own Cloudflare account to reach hosts from any network.",
        zh_hant: "用你自己的 Cloudflare 帳號，不在同一個網路也能連到主機。",
    }
    SetUpAnotherRelayEllipsis {
        en: "Set Up Another Relay…",
        zh_hant: "設定另一個中繼…",
    }
    SetUpRelay {
        en: "Set Up Relay",
        zh_hant: "設定中繼",
    }
    RelayVersionIs {
        en: "Version {version}",
        zh_hant: "版本 {version}",
    }
    RelayVersionUnknown {
        en: "Version Unknown",
        zh_hant: "版本不明",
    }
    RelayHasUpdate {
        en: "Update available",
        zh_hant: "有新版",
    }
    RelayUpToDate {
        en: "Up to date",
        zh_hant: "已是最新版",
    }
    RelayUsedByOne {
        en: "Used by 1 host",
        zh_hant: "1 台主機使用",
    }
    RelayUsedBy {
        en: "Used by {count} hosts",
        zh_hant: "{count} 台主機使用",
    }
    RelayUsedByNone {
        en: "Not used by any host",
        zh_hant: "沒有主機使用",
    }
    RelayExplained {
        en: "A relay service lets you reach your hosts from any network without Tailscale. It runs in your own Cloudflare account, and the free quota is enough to start.",
        zh_hant: "中繼服務讓你不在同一個網路也能連到主機，不需要 Tailscale。它放在你自己的 Cloudflare 帳號，用免費額度就能開始。",
    }
    CreateTokenWith {
        en: "Create a token with these two permissions:",
        zh_hant: "建立一個權杖，需要這兩個權限：",
    }
    WorkersScriptsEditDoes {
        en: "Puts the relay in your account and updates it",
        zh_hant: "把中繼放進你的帳號，並更新它",
    }
    AccountSettingsReadDoes {
        en: "Finds your Cloudflare account",
        zh_hant: "找到你的 Cloudflare 帳號",
    }
    CreateTokenInBrowser {
        en: "Create Token in Browser",
        zh_hant: "在瀏覽器建立權杖",
    }
    PermissionsFilledIn {
        en: "The permissions are already filled in.",
        zh_hant: "權限已經幫你選好。",
    }
    PasteTokenHere {
        en: "Paste the token here:",
        zh_hant: "把權杖貼到這裡：",
    }
    PasteToken {
        en: "Paste Token",
        zh_hant: "貼上權杖",
    }
    CloudflareToken {
        en: "Cloudflare Token",
        zh_hant: "Cloudflare 權杖",
    }
    TokenKeptOnMac {
        en: "The token is kept in your macOS keychain",
        zh_hant: "權杖存在 macOS 的「鑰匙圈」",
    }
    TokenKeptOnWindows {
        en: "The token is kept in Windows Credential Manager",
        zh_hant: "權杖存在 Windows 的「認證管理員」",
    }
    TokenKeptOnLinux {
        en: "The token is kept in your system’s password storage",
        zh_hant: "權杖存在系統的密碼儲存區",
    }
    TokenGoesOnlyToCloudflare {
        en: "{where}. It’s sent only to Cloudflare, and you can delete it at any time. Connecting through the relay doesn’t need it.",
        zh_hant: "{where}，只會送給 Cloudflare，隨時可以刪除。平常經中繼連線不需要權杖。",
    }
    SettingUpRelay {
        en: "Setting Up the Relay…",
        zh_hant: "正在設定中繼…",
    }
    CheckTheToken {
        en: "Check the token",
        zh_hant: "檢查權杖",
    }
    FindCloudflareAccount {
        en: "Find your Cloudflare account",
        zh_hant: "找到你的 Cloudflare 帳號",
    }
    PrepareRelayAddress {
        en: "Prepare the relay address",
        zh_hant: "準備中繼的位址",
    }
    SetUpTheRelay {
        en: "Set up the relay",
        zh_hant: "設定中繼",
    }
    TurnRelayOn {
        en: "Turn the relay on",
        zh_hant: "開啟中繼",
    }
    RelaySafeToInterrupt {
        en: "It’s safe if this is interrupted. Next time, Purrdr first looks at what’s already in Cloudflare and doesn’t create it twice.",
        zh_hant: "中斷也沒關係。再設定一次時，會先看 Cloudflare 上目前的狀態，不會重複建立。",
    }
    CheckingTokenEllipsis {
        en: "Checking the token…",
        zh_hant: "正在檢查權杖…",
    }
    ChooseCloudflareAccount {
        en: "Choose a Cloudflare Account",
        zh_hant: "選擇 Cloudflare 帳號",
    }
    LookingAtRelay {
        en: "Looking at your relay in Cloudflare…",
        zh_hant: "正在查看 Cloudflare 上的中繼…",
    }
    DoneStepsNotRepeated {
        en: "Steps that are already done aren’t repeated.",
        zh_hant: "已經做完的步驟不會再做一次。",
    }
    CreateToken {
        en: "Create Token",
        zh_hant: "建立權杖",
    }
    TokenNotAccepted {
        en: "Cloudflare Didn’t Accept This Token",
        zh_hant: "Cloudflare 不接受這個權杖",
    }
    TokenExpiredOrOff {
        en: "This Token Has Expired or Been Turned Off",
        zh_hant: "這個權杖已過期或被關閉",
    }
    CreateNewTokenNext {
        en: "Create a new one, then paste it here.",
        zh_hant: "請建立一個新的，再貼到這裡。",
    }
    TokenCannotSetUpRelay {
        en: "This Token Can’t Set Up the Relay",
        zh_hant: "這個權杖沒有設定中繼的權限",
    }
    TokenSeesNoAccount {
        en: "This Token Can’t See a Cloudflare Account",
        zh_hant: "這個權杖看不到任何 Cloudflare 帳號",
    }
    CreateRightTokenNext {
        en: "Choose Create Token to get one with the right permissions, then paste it.",
        zh_hant: "按「建立權杖」，權限會幫你選好，再貼上新的。",
    }
    TokenSeesOtherRelay {
        en: "This Token Can’t See This Relay",
        zh_hant: "這個權杖看不到這個中繼",
    }
    UseTheSameAccountNext {
        en: "Create one in the Cloudflare account this relay is in, then paste it here.",
        zh_hant: "請在放這個中繼的 Cloudflare 帳號建立權杖，再貼到這裡。",
    }
    CannotReachCloudflare {
        en: "Couldn’t Reach Cloudflare",
        zh_hant: "連不上 Cloudflare",
    }
    CheckInternetNext {
        en: "Check your internet connection, then try again.",
        zh_hant: "請檢查網路連線，再試一次。",
    }
    CloudflareRefused {
        en: "Cloudflare Couldn’t Set Up the Relay",
        zh_hant: "Cloudflare 無法設定中繼",
    }
    CloudflareRefusedNext {
        en: "Try again. If it keeps failing, update Purrdr.",
        zh_hant: "請再試一次。一直失敗時，請更新 Purrdr。",
    }
    TokenNotSaved {
        en: "Couldn’t Save the Token on This Computer",
        zh_hant: "無法把權杖存在這台電腦",
    }
    FoundExistingRelay {
        en: "Found Your Existing Relay and Added It Here",
        zh_hant: "找到你原本的中繼，已經加到這台電腦",
    }
    NothingNewCreated {
        en: "Version {version}, already up to date. Nothing new was created.",
        zh_hant: "版本 {version}，已是最新版。沒有建立新的。",
    }
    RelayIsReady {
        en: "Your Relay Is Ready",
        zh_hant: "你的中繼已經準備好了",
    }
    LetHostsUseRelay {
        en: "Next, let your hosts use it. Each host needs a one-time setup on the host itself.",
        zh_hant: "接著讓主機使用它。每台主機要在主機上設定一次。",
    }
    UseEllipsis {
        en: "Use…",
        zh_hant: "使用…",
    }
    LetHostUseRelay {
        en: "Let {name} Use the Relay",
        zh_hant: "讓 {name} 使用中繼",
    }
    OfflineConnectFirst {
        en: "Offline. Connect to it first",
        zh_hant: "離線，連上後才能設定",
    }
    AlreadyUsesRelay {
        en: "Already uses this relay",
        zh_hant: "已經在使用這個中繼",
    }
    RelayOnHost {
        en: "Set Up the Relay on {name}",
        zh_hant: "在 {name} 設定中繼",
    }
    RelayOnNewHost {
        en: "Set Up the Relay on a Host",
        zh_hant: "在主機設定中繼",
    }
    RelayStepsForHost {
        en: "Follow these steps to let {name} use your relay.",
        zh_hant: "照下面的步驟，讓 {name} 使用你的中繼。",
    }
    RelayStepsForNewHost {
        en: "Follow these steps to let the host use your relay.",
        zh_hant: "照下面的步驟，讓主機使用你的中繼。",
    }
    RunOnHostTerminal {
        en: "On the host, open a terminal and run:",
        zh_hant: "在主機打開終端機，執行：",
    }
    PasteSetupCode {
        en: "When it asks, paste this setup code:",
        zh_hant: "它詢問時，貼上這個設定碼：",
    }
    SetupCode {
        en: "Setup code",
        zh_hant: "設定碼",
    }
    SetupCodeHidden {
        en: "Setup code, hidden",
        zh_hant: "設定碼，已隱藏",
    }
    SetupCodeIsSecret {
        en: "The code contains a key for this host only. Don’t share it or add it to the command. It’s thrown away when you leave this screen.",
        zh_hant: "設定碼含有金鑰，只給這台主機用，不要給別人，也不要加在指令後面。離開這個畫面就會丟掉。",
    }
    ShowCode {
        en: "Show",
        zh_hant: "顯示",
    }
    HideCode {
        en: "Hide",
        zh_hant: "隱藏",
    }
    ShowSetupCode {
        en: "Show Setup Code",
        zh_hant: "顯示設定碼",
    }
    HideSetupCode {
        en: "Hide Setup Code",
        zh_hant: "隱藏設定碼",
    }
    CopySetupCode {
        en: "Copy Setup Code",
        zh_hant: "拷貝設定碼",
    }
    SetupCodeCopied {
        en: "Copied. It’s cleared from the clipboard in 2 minutes.",
        zh_hant: "已拷貝，2 分鐘後會從剪貼簿清掉。",
    }
    RelayAfterSetup {
        en: "When it’s set, Purrdr adds the relay to this host by itself.",
        zh_hant: "設定好後，Purrdr 會自己替這台主機加上中繼。",
    }
    WaitingForHostRelay {
        en: "Waiting for {name} to finish…",
        zh_hant: "正在等 {name} 設定完成…",
    }
    HostRelayReady {
        en: "{name} can now connect through the relay.",
        zh_hant: "{name} 已經可以用中繼連線。",
    }
    RelayAddedLast {
        en: "It’s last in the list of connections. You can change the order on the host page.",
        zh_hant: "加在連線方式的最後一個，可以在主機頁改順序。",
    }
    RelayNotAdded {
        en: "Couldn’t Add the Relay to {name}",
        zh_hant: "沒有替 {name} 加上中繼",
    }
    RelayNotAddedNext {
        en: "The host is on the relay, but Purrdr couldn’t save how to connect through it.",
        zh_hant: "主機已經接到中繼，但 Purrdr 還沒有存好用中繼連線的方式。",
    }
    RelayNeedsDirect {
        en: "Purrdr is connected to this host through a relay. Switch to HTTPS or SSH on the host page, then check again.",
        zh_hant: "現在是經中繼連到這台主機。請先在主機頁改用 HTTPS 或 SSH，再重新檢查。",
    }
    OldRelayMayHaveStopped {
        en: "The host is on the relay, but Purrdr couldn’t save the new way in. The relay connection it had may not work until you check again.",
        zh_hant: "主機已經接到中繼，但 Purrdr 還沒有存好新的登入資料。原本的中繼連線可能不能用了，請重新檢查。",
    }
    AskToLeaveCode {
        en: "Leave This Screen?",
        zh_hant: "要離開嗎？",
    }
    LeavingDropsCode {
        en: "The setup code is thrown away. You’ll get a new one next time and need to paste it on the host again.",
        zh_hant: "設定碼會丟掉。下次要重新產生一組，再到主機貼一次。",
    }
    StayHere {
        en: "Stay",
        zh_hant: "留在這裡",
    }
    Leave {
        en: "Leave",
        zh_hant: "離開",
    }
    HostNotOnRelay {
        en: "{name} Isn’t on the Relay Yet",
        zh_hant: "{name} 還沒有接到中繼",
    }
    HostNotOnRelayNext {
        en: "Make sure the terminal on the host says it’s done. The code still works.",
        zh_hant: "請確認主機的終端機顯示已設定完成。設定碼還可以用。",
    }
    CopyWholeCode {
        en: "Copy the Whole Code and Paste It Again",
        zh_hant: "請拷貝整行設定碼再貼一次",
    }
    CodeIsOneLine {
        en: "It’s a single line that starts with purrdr-relay-v1.",
        zh_hant: "設定碼是一整行，開頭是 purrdr-relay-v1。",
    }
    MakeNewCode {
        en: "Make a New One",
        zh_hant: "產生新的",
    }
    HostSwitchesRelay {
        en: "This Host Will Switch to This Relay",
        zh_hant: "這台主機會改用這個中繼",
    }
    OldRelayDevices {
        en: "Devices that connect through the old relay need to be set up again.",
        zh_hant: "經原本的中繼連線的裝置，都要重新設定才能再連上。",
    }
    HostShowsLink {
        en: "The Host Shows a Pairing Link When It’s Done",
        zh_hant: "主機設定好後會顯示配對連結",
    }
    PasteLinkInAddHost {
        en: "Paste it in Add Host to pair through the relay.",
        zh_hant: "把連結貼到「新增主機」，就能經中繼配對。",
    }
    UpdateServiceFirst {
        en: "Update the host service on the host first:",
        zh_hant: "請先在主機上更新主機服務：",
    }
    RelayAddress {
        en: "Address",
        zh_hant: "位址",
    }
    HostsThatUseRelay {
        en: "Hosts That Use It",
        zh_hant: "使用它的主機",
    }
    RelayInUseNow {
        en: "Using the relay now",
        zh_hant: "目前使用中繼",
    }
    RelayIsBackup {
        en: "Backup, now using {method}",
        zh_hant: "備用，目前使用 {method}",
    }
    LetAnotherHostUse {
        en: "Let Another Host Use It…",
        zh_hant: "讓另一台主機使用…",
    }
    TokenExpires {
        en: "Expires",
        zh_hant: "到期日",
    }
    TokenNeverExpires {
        en: "Never",
        zh_hant: "沒有到期日",
    }
    TokenKeptIn {
        en: "Kept In",
        zh_hant: "存在",
    }
    KeptInKeychain {
        en: "This computer’s keychain",
        zh_hant: "這台電腦的鑰匙圈",
    }
    KeptInCredentialManager {
        en: "Windows Credential Manager",
        zh_hant: "Windows 的認證管理員",
    }
    KeptInPasswordStorage {
        en: "This computer’s password storage",
        zh_hant: "這台電腦的密碼儲存區",
    }
    RenewTokenEllipsis {
        en: "Replace Token…",
        zh_hant: "換新權杖…",
    }
    RenewToken {
        en: "Replace Token",
        zh_hant: "換新權杖",
    }
    AddTokenEllipsis {
        en: "Add Token…",
        zh_hant: "加入權杖…",
    }
    AddToken {
        en: "Add Token",
        zh_hant: "加入權杖",
    }
    Delete {
        en: "Delete",
        zh_hant: "刪除",
    }
    DeleteTokenEllipsis {
        en: "Delete Token…",
        zh_hant: "刪除權杖…",
    }
    TokenNotHere {
        en: "Not on this computer",
        zh_hant: "不在這台電腦",
    }
    WhatTokenIsFor {
        en: "Connecting works as usual. Add the token to update or delete the relay.",
        zh_hant: "照常可以連線。要更新或刪除，請先加入權杖。",
    }
    AskToDeleteToken {
        en: "Delete the Cloudflare Token?",
        zh_hant: "要刪除 Cloudflare 權杖嗎？",
    }
    WhatDeletingTokenDoes {
        en: "The relay keeps working. To update or delete it, you’ll need to add a token again.",
        zh_hant: "中繼照常可以連線。之後要更新或刪除中繼，要再加入權杖。",
    }
    TokenNotDeleted {
        en: "Couldn’t Delete the Token from This Computer",
        zh_hant: "無法從這台電腦刪除權杖",
    }
    TokenExpiresIn {
        en: "Your Cloudflare Token Expires in {count} Days",
        zh_hant: "你的 Cloudflare 權杖 {count} 天後到期",
    }
    TokenExpiresTomorrow {
        en: "Your Cloudflare Token Expires Tomorrow",
        zh_hant: "你的 Cloudflare 權杖明天到期",
    }
    TokenExpiresToday {
        en: "Your Cloudflare Token Expires Today",
        zh_hant: "你的 Cloudflare 權杖今天到期",
    }
    TokenHasExpired {
        en: "Your Cloudflare Token Has Expired",
        zh_hant: "你的 Cloudflare 權杖已經過期",
    }
    TokenNoLongerWorks {
        en: "Your Cloudflare Token No Longer Works",
        zh_hant: "你的 Cloudflare 權杖已經失效",
    }
    RenewTokenNext {
        en: "Create a new one to keep updating the relay. Connections aren’t affected.",
        zh_hant: "建立新的權杖，才能繼續更新中繼。連線不受影響。",
    }
    RenewDeadTokenNext {
        en: "Create a new one to keep updating the relay.",
        zh_hant: "建立新的權杖，才能繼續更新中繼。",
    }
    TokenIsExpiring {
        en: "Your Cloudflare Token Is Expiring",
        zh_hant: "你的 Cloudflare 權杖快到期了",
    }
    ItExpiresIn {
        en: "It expires in {count} days.",
        zh_hant: "{count} 天後到期。",
    }
    ItExpiresTomorrow {
        en: "It expires tomorrow.",
        zh_hant: "明天到期。",
    }
    ItExpiresToday {
        en: "It expires today.",
        zh_hant: "今天到期。",
    }
    RenewTokenInPurrdr {
        en: "Create a new one in Purrdr to keep updating the relay.",
        zh_hant: "到 Purrdr 建立新的權杖，才能繼續更新中繼。",
    }
    UpdateRelayEllipsis {
        en: "Update Relay…",
        zh_hant: "更新中繼…",
    }
    AskToUpdateRelay {
        en: "Update the Relay to {version}?",
        zh_hant: "要把中繼更新到 {version} 嗎？",
    }
    RelayUpdateDrops {
        en: "{names} is connected through the relay. It drops for a few seconds, then reconnects by itself. Hosts connected over HTTPS or SSH aren’t affected.",
        zh_hant: "{names} 現在經中繼連線，更新時會中斷幾秒，之後自動重新連線。用 HTTPS 或 SSH 連線的主機不受影響。",
    }
    RelayUpdateDropsSeveral {
        en: "{names} are connected through the relay. They drop for a few seconds, then reconnect by themselves. Hosts connected over HTTPS or SSH aren’t affected.",
        zh_hant: "{names} 現在經中繼連線，更新時會中斷幾秒，之後自動重新連線。用 HTTPS 或 SSH 連線的主機不受影響。",
    }
    RelayUpdateDropsNone {
        en: "No host on this computer is using the relay right now. Other devices connected through it drop for a few seconds, then reconnect by themselves.",
        zh_hant: "這台電腦上目前沒有主機經中繼連線。其他經中繼連線的裝置會中斷幾秒，之後自動重新連線。",
    }
    RelayConnectionsDrop {
        en: "Relay connections drop for a few seconds.",
        zh_hant: "經中繼的連線會中斷幾秒。",
    }
    RelayUpdatedTo {
        en: "Relay updated to {version}.",
        zh_hant: "中繼已更新到 {version}。",
    }
    ConnectedAgain {
        en: "{names} is connected again.",
        zh_hant: "{names} 已重新連線。",
    }
    ConnectedAgainSeveral {
        en: "{names} are connected again.",
        zh_hant: "{names} 已重新連線。",
    }
    RelayNotUpdated {
        en: "The Relay Wasn’t Updated",
        zh_hant: "沒有更新中繼",
    }
    RelayNotUpdatedNext {
        en: "It’s still {version}, and you can keep using it. Check your internet connection and the token, then try again.",
        zh_hant: "還是 {version}，可以繼續使用。請檢查網路連線與權杖，再試一次。",
    }
    NotSureRelayUpdated {
        en: "Not Sure the Relay Was Updated",
        zh_hant: "不確定中繼有沒有更新",
    }
    NotSureRelayUpdatedNext {
        en: "Check Again reads the current version and doesn’t update again.",
        zh_hant: "重新檢查會讀取目前的版本，不會再更新一次。",
    }
    RelayIsNewer {
        en: "Your Relay Is Newer Than This Version of Purrdr",
        zh_hant: "你的中繼比這個版本的 Purrdr 還新",
    }
    RelayIsNewerNext {
        en: "Update Purrdr. Current connections aren’t affected.",
        zh_hant: "請更新 Purrdr。目前的連線不受影響。",
    }
    RelayNotInCloudflare {
        en: "This Relay Is No Longer in Cloudflare",
        zh_hant: "這個中繼已經不在 Cloudflare 上",
    }
    RelayNotInCloudflareNext {
        en: "Remove it from this computer, or set up a relay again.",
        zh_hant: "請從這台電腦移除，或重新設定中繼。",
    }
    Maintenance {
        en: "Maintenance",
        zh_hant: "維護",
    }
    RemoveRelayHere {
        en: "Remove from This Computer",
        zh_hant: "從這台電腦移除",
    }
    RemoveRelayHereDoes {
        en: "The relay in Cloudflare and your other devices aren’t affected.",
        zh_hant: "Cloudflare 上的中繼與其他裝置不受影響。",
    }
    DeleteRelayFromCloudflare {
        en: "Delete Relay from Cloudflare",
        zh_hant: "從 Cloudflare 刪除中繼",
    }
    DeleteRelayDoes {
        en: "Hosts and devices that use it can no longer connect through it.",
        zh_hant: "使用它的主機與裝置都不能再經中繼連線。",
    }
    AskToRemoveRelay {
        en: "Remove This Relay from This Computer?",
        zh_hant: "要從這台電腦移除這個中繼服務嗎？",
    }
    WhatRemovingRelayDoes {
        en: "The token kept here is deleted. The relay in Cloudflare and your other devices aren’t affected.",
        zh_hant: "存在這裡的權杖會刪除。Cloudflare 上的中繼與你其他的裝置不受影響。",
    }
    AskToDeleteRelay {
        en: "Delete This Relay from Cloudflare?",
        zh_hant: "要從 Cloudflare 刪除這個中繼嗎？",
    }
    WhatDeletingRelayDoes {
        en: "Hosts that your phone and other computers reach through this relay will stop connecting too. You can’t undo this.",
        zh_hant: "手機與其他電腦上經這個中繼連線的主機也會連不上，而且不能復原。",
    }
    DeleteRelay {
        en: "Delete Relay",
        zh_hant: "刪除中繼",
    }
    HostsHereThatUseRelay {
        en: "Hosts on this computer that use it",
        zh_hant: "這台電腦上使用它的主機",
    }
    CannotConnectWithoutRelay {
        en: "Can’t connect. No other connection",
        zh_hant: "會連不上，沒有其他連線方式",
    }
    UsesAnotherWay {
        en: "Uses {method} instead",
        zh_hant: "改用 {method}",
    }
    RelayRemovedHere {
        en: "The Relay Was Removed from This Computer",
        zh_hant: "已從這台電腦移除中繼服務",
    }
    RelayDeletedFromCloudflare {
        en: "The Relay Was Deleted from Cloudflare",
        zh_hant: "已從 Cloudflare 刪除中繼",
    }
    RevokeTheToken {
        en: "Revoke the token you made for Purrdr in Cloudflare so it can’t be used any more.",
        zh_hant: "請到 Cloudflare 撤銷為 Purrdr 建立的權杖，避免它被繼續使用。",
    }
    OpenCloudflare {
        en: "Open Cloudflare",
        zh_hant: "打開 Cloudflare",
    }
    DeletingRelay {
        en: "Deleting the relay from Cloudflare…",
        zh_hant: "正在從 Cloudflare 刪除中繼…",
    }
    RelayNotDeleted {
        en: "Couldn’t Delete the Relay from Cloudflare",
        zh_hant: "無法從 Cloudflare 刪除中繼",
    }
    RelayNotDeletedNext {
        en: "Check your internet connection and that the token still works, then try again.",
        zh_hant: "請檢查網路連線與權杖是否仍有效，再試一次。",
    }
    NotSureRelayDeleted {
        en: "Not Sure the Relay Was Deleted",
        zh_hant: "不確定中繼有沒有刪除",
    }
    NotSureRelayDeletedNext {
        en: "Check Again looks for the relay in Cloudflare and doesn’t delete again.",
        zh_hant: "重新檢查會看 Cloudflare 上還有沒有這個中繼，不會再刪一次。",
    }
    HostHasNoConnection {
        en: "{name} Has No Connection Left",
        zh_hant: "{name} 沒有連線方式了",
    }
    HostHasNoConnectionNext {
        en: "It stays in your list. Add a connection to use it again.",
        zh_hant: "主機留在清單裡，新增一種連線方式就能再用。",
    }
    TokenExpiring {
        en: "Cloudflare token expiring",
        zh_hant: "Cloudflare 權杖快到期",
    }
    WhenTokenExpiringIsTold {
        en: "30 days, 7 days, and 1 day before it expires.",
        zh_hant: "到期前 30 天、7 天與 1 天各通知一次。",
    }
    NoChatsTitle {
        en: "No Chats Yet",
        zh_hant: "還沒有聊天",
    }
    StartFromHereOrThere {
        en: "Start one here or on the host, and it will appear in the list.",
        zh_hant: "從這裡新增一個，或在主機上開始，都會出現在列表。",
    }
    StartChatsOnTheHost {
        en: "Start one on the host, and it will appear in the list.",
        zh_hant: "在主機上開始一個，就會出現在列表。",
    }
    NoToolYet {
        en: "No Tool to Run Agents Yet",
        zh_hant: "還沒有能開 Agent 的工具",
    }
    InstallOneToStart {
        en: "Install a tool on {name} to get started.",
        zh_hant: "在 {name} 上裝一個工具就能開始。",
    }
    ChooseToolEllipsis {
        en: "Choose a Tool…",
        zh_hant: "選一個工具…",
    }
    ToolIsNotPairedTitle {
        en: "{name} Isn’t Paired Yet",
        zh_hant: "{name} 還沒有配對",
    }
    PairToSeeChats {
        en: "Once paired, chats in {name} on {host} will appear here.",
        zh_hant: "配對後，{host} 上 {name} 的聊天會出現在這裡。",
    }
    StartToSeeChats {
        en: "Once it runs, chats in {name} on {host} will appear here.",
        zh_hant: "啟動後，{host} 上 {name} 的聊天會出現在這裡。",
    }
    MakeOneToolWork {
        en: "Get One Tool Working First",
        zh_hant: "先讓一個工具能用",
    }
    ToolIsNotStarted {
        en: "{name} isn’t running.",
        zh_hant: "{name} 沒有啟動。",
    }
    ToolIsNotPairedYet {
        en: "{name} isn’t paired yet.",
        zh_hant: "{name} 還沒有配對。",
    }
    ToolHasToBePairedAgain {
        en: "{name} has to be paired again.",
        zh_hant: "{name} 要重新配對。",
    }
    ToolHasToBeUpdated {
        en: "{name} has to be updated.",
        zh_hant: "{name} 要更新。",
    }
    PairToolEllipsis {
        en: "Pair {name}…",
        zh_hant: "配對 {name}…",
    }
    StartToolEllipsis {
        en: "Start {name}…",
        zh_hant: "啟動 {name}…",
    }
    UpdateToolEllipsis {
        en: "Update {name}…",
        zh_hant: "更新 {name}…",
    }
    ShowTool {
        en: "Show {name}",
        zh_hant: "看 {name}",
    }
    HostIsReady {
        en: "{name} Is Ready",
        zh_hant: "{name} 可以使用",
    }
    HerdrStoppedOthersWork {
        en: "herdr isn’t running, so chats started in herdr won’t update for now. Chats in {name} aren’t affected.",
        zh_hant: "herdr 沒有啟動，在 herdr 裡開的聊天暫時不會更新。{name} 的聊天不受影響。",
    }
    PurrdrInstallsTool {
        en: "Purrdr installs it for you. You can start a chat as soon as it’s done.",
        zh_hant: "Purrdr 幫你安裝，裝好就能開始聊天。",
    }
    InstallToolYourself {
        en: "Install it on the host, then pair it with Purrdr.",
        zh_hant: "在主機上安裝，再和 Purrdr 配對。",
    }
    NoToolOnThisHost {
        en: "This host doesn’t have a tool that runs agents yet. Install one to get started. You can add more later.",
        zh_hant: "這台主機還沒有能開 Agent 的工具。裝一個就能開始，之後也能再加其他工具。",
    }
    PairBeforeChats {
        en: "{host} has {name}, but it isn’t paired yet. Pair it to see your chats.",
        zh_hant: "{host} 上有 {name}，但還沒有配對。配對後才看得到聊天。",
    }
    ChatsOpenAfterPairing {
        en: "The chat list opens by itself once it’s paired.",
        zh_hant: "配對好之後，會自動打開聊天列表。",
    }
    ChatsComeAfterPairing {
        en: "Your chats show up here after you pair {name}",
        zh_hant: "配對 {name} 後，聊天會出現在這裡",
    }
    ChatsComeAfterSetup {
        en: "Your chats show up here after you set up a tool",
        zh_hant: "設定好工具後，聊天會出現在這裡",
    }
    SetUpLater {
        en: "Set Up Later",
        zh_hant: "稍後再設定",
    }
    NoWorkingTool {
        en: "No working tool",
        zh_hant: "沒有能用的工具",
    }
    NewInProjectEllipsis {
        en: "New in Project…",
        zh_hant: "在專案中新增…",
    }
    NewBotEllipsis {
        en: "New Bot…",
        zh_hant: "新增 Bot…",
    }
    NewBotGroupEllipsis {
        en: "New Bot Group…",
        zh_hant: "新增 Bot 群組…",
    }
    AddTheseOnTheHost {
        en: "Add These in {name} on the Host",
        zh_hant: "請在主機上的 {name} 新增",
    }
    HostIsViewOnly {
        en: "{name} Is View Only",
        zh_hant: "{name} 只能查看，不能新增",
    }
    ToolTurnedThisOff {
        en: "{name} Has This Turned Off",
        zh_hant: "{name} 沒有開啟這項功能",
    }
    NothingToAddHere {
        en: "{name} Can’t Add Anything Right Now",
        zh_hant: "{name} 現在沒有可以新增的項目",
    }
    NewInProject {
        en: "New in Project",
        zh_hant: "在專案中新增",
    }
    NewBot {
        en: "New Bot",
        zh_hant: "新增 Bot",
    }
    NewBotGroup {
        en: "New Bot Group",
        zh_hant: "新增 Bot 群組",
    }
    ProjectOfTool {
        en: "Project",
        zh_hant: "專案",
    }
    WorktreeOfProject {
        en: "Worktree",
        zh_hant: "工作區",
    }
    NewWorktreeOfProject {
        en: "New Worktree",
        zh_hant: "新的工作區",
    }
    NewWorktreeIsACopy {
        en: "A new worktree is a separate copy of the project, so it doesn’t affect work in progress.",
        zh_hant: "新的工作區是專案的一份獨立副本，不影響正在做的事。",
    }
    ExistingWorktrees {
        en: "Existing",
        zh_hant: "現有的",
    }
    OpenIn {
        en: "Open In",
        zh_hant: "打開方式",
    }
    OpensInChatView {
        en: "Chat View",
        zh_hant: "聊天畫面",
    }
    OpensInChatViewTold {
        en: "Read the chat and approve in Purrdr.",
        zh_hant: "在 Purrdr 裡看對話與核准。",
    }
    OpensInCommandLine {
        en: "Command Line",
        zh_hant: "命令列",
    }
    OpensInCommandLineTold {
        en: "Use the agent’s own interface.",
        zh_hant: "直接用 Agent 自己的畫面。",
    }
    AddAnotherFolder {
        en: "Add Another Folder…",
        zh_hant: "加入其他資料夾…",
    }
    NoProjectsYet {
        en: "{name} has no projects yet. Choose a folder to add one.",
        zh_hant: "{name} 還沒有專案。選一個資料夾加進來。",
    }
    NoWorktreesToUse {
        en: "This project has no worktree to use, and a new one can’t be added. Choose another project.",
        zh_hant: "這個專案沒有能用的工作區，也不能新增。請選別的專案。",
    }
    BotName {
        en: "Name",
        zh_hant: "名字",
    }
    ProjectOptional {
        en: "Project (Optional)",
        zh_hant: "專案（選填）",
    }
    ProjectOfBotTold {
        en: "With a project, the bot can use what’s in it. Without one, it works in its own folder.",
        zh_hant: "選了專案，Bot 就能使用那個專案的內容；不選就在自己的資料夾工作。",
    }
    NoProjectChosen {
        en: "None",
        zh_hant: "不指定",
    }
    CannotReadProjects {
        en: "Couldn’t load projects from the host.",
        zh_hant: "沒有讀到主機上的專案。",
    }
    ChooseTool {
        en: "Choose a Tool",
        zh_hant: "選一個工具",
    }
    ChooseAnAgent {
        en: "Choose an Agent",
        zh_hant: "選一個 Agent",
    }
    ChooseAProject {
        en: "Choose a Project",
        zh_hant: "選一個專案",
    }
    ChooseAWorktree {
        en: "Choose a Worktree",
        zh_hant: "選一個工作區",
    }
    ToolDecidesPermissions {
        en: "Couldn’t load the choices. The tool decides what this bot may do.",
        zh_hant: "沒有讀到選項，權限由工具決定。",
    }
    MessageLeftUnlistedTold {
        en: "The chat was created but isn’t in the list yet. Your message is still here, so copy it before you leave.",
        zh_hant: "聊天已經開好，但還沒出現在列表。訊息還在這裡，離開前可以先拷貝。",
    }
    CreateItem {
        en: "Create",
        zh_hant: "建立",
    }
    Members {
        en: "Members",
        zh_hant: "成員",
    }
    MembersSelected {
        en: "{count} selected",
        zh_hant: "已選 {count} 個",
    }
    ChooseMembers {
        en: "Choose 1 to 32 bots. Every member sees messages sent to the group.",
        zh_hant: "可以選 1 到 32 個 Bot。傳給群組的訊息，每個成員都會看到。",
    }
    NoMembersYet {
        en: "No members selected yet.",
        zh_hant: "還沒有選成員。",
    }
    ItemOnlyWatching {
        en: "This Computer Can Only Watch {host}",
        zh_hant: "這台電腦在 {host} 只能看，不能新增",
    }
    PairAgainToAdd {
        en: "To add things, pair again on {host} without choosing read-only.",
        zh_hant: "要新增，請在 {host} 重新配對，不要選唯讀。",
    }
    UpdateToAddHere {
        en: "Update the Host Service to Add From Here",
        zh_hant: "更新主機服務，才能從這裡新增",
    }
    UntilThenAddThere {
        en: "Until then, add these in {name} on the host.",
        zh_hant: "更新前，請直接在主機上的 {name} 新增。",
    }
    UpdatePurrdrToAddHere {
        en: "Update Purrdr to Add This Here",
        zh_hant: "更新 Purrdr，才能從這裡新增",
    }
    HostAsksForMore {
        en: "{host} asks for something this version doesn’t know. Until then, add it in {name} on the host.",
        zh_hant: "{host} 要求填寫這個版本還不認得的內容。更新前，請直接在主機上的 {name} 新增。",
    }
    AddWhenHostIsBack {
        en: "You can add this when {host} is back online, or choose another host.",
        zh_hant: "{host} 恢復連線後就能新增，也可以改選別台主機。",
    }
    ToolStoppedCannotAdd {
        en: "{name} Isn’t Running, So You Can’t Add",
        zh_hant: "{name} 沒在執行，不能新增",
    }
    OpenToolThenTryAgain {
        en: "Open {name} on the host, then try again.",
        zh_hant: "在主機上打開 {name}，再試一次。",
    }
    ToolNotPairedCannotAdd {
        en: "{name} Isn’t Paired, So You Can’t Add",
        zh_hant: "{name} 沒有配對，不能新增",
    }
    PairToolToAdd {
        en: "Pair {name} on {host} first.",
        zh_hant: "請先在 {host} 配對 {name}。",
    }
    ToolTooOldCannotAdd {
        en: "Update {name} to Add From Here",
        zh_hant: "更新 {name}，才能從這裡新增",
    }
    UpdateToolOnTheHost {
        en: "{name} on {host} is too old for this.",
        zh_hant: "{host} 上的 {name} 版本太舊。",
    }
    ToolMissingCannotAdd {
        en: "{name} Isn’t on {host}",
        zh_hant: "{host} 沒有 {name}",
    }
    ToolMissingTold {
        en: "Install and open {name} on the host, then try again.",
        zh_hant: "在主機安裝並打開 {name}，再試一次。",
    }
    ToolUnknownCannotAdd {
        en: "{name} Isn’t Answering",
        zh_hant: "{name} 沒有回應",
    }
    ToolUnknownTold {
        en: "Make sure {name} is open on the host, then try again.",
        zh_hant: "確認主機上的 {name} 開著，再試一次。",
    }
    BotsAreTurnedOff {
        en: "Bots Are Turned Off in {name} on {host}",
        zh_hant: "{host} 的 {name} 沒有開啟 Bot 功能",
    }
    FeatureIsTurnedOff {
        en: "This Is Turned Off in {name} on {host}",
        zh_hant: "{host} 的 {name} 沒有開啟這項功能",
    }
    TurnOnInTool {
        en: "Turn them on in {name}’s settings on the host, then try again.",
        zh_hant: "在主機的 {name} 設定裡開啟，再試一次。",
    }
    TurnFeatureOnInTool {
        en: "Turn it on in {name}’s settings on the host, then try again.",
        zh_hant: "在主機的 {name} 設定裡開啟，再試一次。",
    }
    ItemNotOffered {
        en: "{name} on {host} Can’t Add This",
        zh_hant: "{host} 的 {name} 不能新增這一種",
    }
    ItemNotOfferedTold {
        en: "Choose another host, or add it in {name} on the host.",
        zh_hant: "可以改選別台主機，或直接在主機上的 {name} 新增。",
    }
    ItemUnreadable {
        en: "Couldn’t Load What You Can Choose",
        zh_hant: "沒有讀到可以選的項目",
    }
    ItemUnreadableTold {
        en: "{host} didn’t answer. What you entered is still here.",
        zh_hant: "{host} 沒有回應。填好的內容都還在。",
    }
    NoAgentsInTool {
        en: "{name} on {host} Has No Agents",
        zh_hant: "{host} 的 {name} 沒有可以用的 Agent",
    }
    NoAgentsInToolTold {
        en: "Install an agent on the host, such as Claude Code, then try again.",
        zh_hant: "請先在主機安裝 Agent，例如 Claude Code，再試一次。",
    }
    AddABotFirst {
        en: "Add a Bot First",
        zh_hant: "先新增一個 Bot",
    }
    GroupNeedsABot {
        en: "A bot group needs at least one bot.",
        zh_hant: "Bot 群組至少要有一個 Bot。",
    }
    BotNameTaken {
        en: "There’s Already a Bot Named “{name}”",
        zh_hant: "已經有叫「{name}」的 Bot",
    }
    GroupNameTaken {
        en: "There’s Already a Bot Group Named “{name}”",
        zh_hant: "已經有叫「{name}」的 Bot 群組",
    }
    ChooseAnotherName {
        en: "Choose another name. Everything else you entered is still here.",
        zh_hant: "請換一個名字。其他內容都還在。",
    }
    NameNotAccepted {
        en: "This Name Can’t Be Used",
        zh_hant: "這個名字不能用",
    }
    NameNotAcceptedTold {
        en: "Choose a shorter name without special characters. Everything else you entered is still here.",
        zh_hant: "請換一個短一點、沒有特殊符號的名字。其他內容都還在。",
    }
    AgentIsNotInstalled {
        en: "{agent} Isn’t on {host}",
        zh_hant: "{host} 沒有安裝 {agent}",
    }
    AgentIsNotInstalledTold {
        en: "Install it on the host, or choose another agent. Everything else you entered is still here.",
        zh_hant: "在主機安裝，或改選別的 Agent。其他內容都還在。",
    }
    NothingWasCreated {
        en: "Nothing Was Created",
        zh_hant: "沒有建立",
    }
    OpeningNoLongerOffered {
        en: "{agent} can’t be opened this way anymore. Choose another way to open it.",
        zh_hant: "{agent} 不能再用這種方式打開。請改選別的打開方式。",
    }
    ChosenProjectGone {
        en: "This project is no longer in {name}. Choose another one.",
        zh_hant: "這個專案已經不在 {name} 裡。請選別的專案。",
    }
    ChosenWorktreeGone {
        en: "This worktree is no longer there. Choose another one.",
        zh_hant: "這個工作區已經不在了。請選別的工作區。",
    }
    ChosenBotGone {
        en: "One of these bots is no longer there. Check the members, then try again.",
        zh_hant: "其中一個 Bot 已經不在了。請確認成員，再試一次。",
    }
    ProjectAsksAboutSetup {
        en: "This project asks what to do when a worktree is created. Create it in {name} on the host.",
        zh_hant: "這個專案建立工作區時需要先做選擇。請在主機上的 {name} 建立。",
    }
    ToolDidNotCreate {
        en: "{name} didn’t accept this. Check it on the host, then try again.",
        zh_hant: "{name} 沒有接受。請在主機上確認，再試一次。",
    }
    WorktreeReadyAgentNotStarted {
        en: "The Worktree Is Ready, but {agent} Didn’t Start",
        zh_hant: "工作區已建好，但 {agent} 沒有啟動",
    }
    WorktreeStays {
        en: "The worktree {name} stays. Try Again only starts the agent and doesn’t create another one.",
        zh_hant: "工作區 {name} 會留著。再試一次只會啟動 Agent，不會再建一個。",
    }
    FirstMessageNotDelivered {
        en: "The First Message Wasn’t Delivered",
        zh_hant: "第一則訊息沒有送到",
    }
    FirstMessageInTheBox {
        en: "The chat is ready. Your message is in the message box, so you can send it again.",
        zh_hant: "聊天已經開好。訊息放在輸入框，可以再送一次。",
    }
    FirstMessageMayHaveArrived {
        en: "The First Message May Not Have Arrived",
        zh_hant: "不確定第一則訊息有沒有送到",
    }
    FirstMessageCheckFirst {
        en: "The chat is ready. Check whether the message is already there before you send it again. It’s in the message box.",
        zh_hant: "聊天已經開好。訊息放在輸入框，請先看對話裡有沒有，再決定要不要重送。",
    }
    OpenChat {
        en: "Open Chat",
        zh_hant: "打開聊天",
    }
    NotSureItWasCreated {
        en: "Not Sure It Was Created",
        zh_hant: "不確定有沒有建立成功",
    }
    CheckTheListFirst {
        en: "The connection dropped before the host answered. Check the list before you try again.",
        zh_hant: "連線在主機回覆前中斷了。請先看列表裡有沒有，再決定要不要重做。",
    }
    LookOrTryAgain {
        en: "The connection dropped before the host answered. Look at the list, or try again. Trying again doesn’t create a second one.",
        zh_hant: "連線在主機回覆前中斷了。請看列表裡有沒有，或再試一次；再試一次不會多出一個。",
    }
    ShowList {
        en: "Show List",
        zh_hant: "查看列表",
    }
    CreatedNotListed {
        en: "Created, but Not in the List Yet",
        zh_hant: "建立好了，列表還沒出現",
    }
    CreatedNotListedTold {
        en: "It appears in the list when {name} reports it.",
        zh_hant: "{name} 回報之後，就會出現在列表。",
    }
    BotReadyChatNotOpened {
        en: "The Bot Is Ready, but Its Chat Didn’t Open",
        zh_hant: "Bot 已建好，但聊天沒有打開",
    }
    OpenBotInTool {
        en: "Open the bot in {name} on the host, and its chat appears in the list.",
        zh_hant: "在主機上的 {name} 打開這個 Bot，聊天就會出現在列表。",
    }
    CreatingOnHost {
        en: "Creating on {host}…",
        zh_hant: "正在 {host} 上建立…",
    }
    OpensByItself {
        en: "It opens by itself when it’s ready.",
        zh_hant: "完成後會自動打開。",
    }
    DiscardNewItem {
        en: "Discard This?",
        zh_hant: "要放棄嗎？",
    }
    DiscardWhileCreating {
        en: "The host is still creating it. It appears in the list when it’s done.",
        zh_hant: "主機還在建立。完成後會出現在列表。",
    }
    AddProject {
        en: "Add Project",
        zh_hant: "加入專案",
    }
    FolderBecomesAProject {
        en: "The folder you choose is added to {name} as a project.",
        zh_hant: "選好的資料夾會加入 {name}，成為一個專案。",
    }
    AddFolderAsProject {
        en: "Add",
        zh_hant: "加入",
    }
    AddingProjectNow {
        en: "Adding…",
        zh_hant: "正在加入…",
    }
    ProjectNotAdded {
        en: "The Project Wasn’t Added",
        zh_hant: "沒有加入專案",
    }
    ProjectMayBeAdded {
        en: "Not Sure the Project Was Added",
        zh_hant: "不確定有沒有加入專案",
    }
    ProjectMayBeAddedTold {
        en: "The connection dropped before the host answered. Close this and check the project list before you try again.",
        zh_hant: "連線在主機回覆前中斷了。請先關閉這裡，看專案清單裡有沒有，再決定要不要重做。",
    }
    NewFolderEllipsis {
        en: "New Folder…",
        zh_hant: "新增資料夾…",
    }
    NewFolderInside {
        en: "It’s created in “{folder}” on {host}.",
        zh_hant: "會建立在 {host} 的「{folder}」裡。",
    }
    FolderNameLabel {
        en: "Folder Name",
        zh_hant: "資料夾名稱",
    }
    CreateFolder {
        en: "Create",
        zh_hant: "新增",
    }
    CreatingFolder {
        en: "Creating…",
        zh_hant: "正在新增…",
    }
    FolderNameNotAllowed {
        en: "This name can’t be used. Choose a shorter name without slashes.",
        zh_hant: "這個名稱不能用。請換一個短一點、沒有斜線的名稱。",
    }
    FolderMayBeCreated {
        en: "The host didn’t answer, so the folder may already be there. Check the list before you try again.",
        zh_hant: "主機沒有回覆，資料夾可能已經建好。請先看清單，再決定要不要重試。",
    }
    FolderNotCreated {
        en: "The folder wasn’t created. Try again.",
        zh_hant: "沒有建立資料夾。請再試一次。",
    }
    NewMenu {
        en: "New",
        zh_hant: "新增",
    }
    ModelFromNextMessage {
        en: "{name} will be used from the next message.",
        zh_hant: "從下一則訊息開始使用 {name}。",
    }
    EffortFromNextMessage {
        en: "Reasoning effort will be {name} from the next message.",
        zh_hant: "從下一則訊息開始，推理強度改為「{name}」。",
    }
    ModeFromNextMessage {
        en: "Permission mode will be {name} from the next message.",
        zh_hant: "從下一則訊息開始，權限模式改為「{name}」。",
    }
    UltracodeOnFromNextMessage {
        en: "Ultracode will be on from the next message.",
        zh_hant: "從下一則訊息開始使用 Ultracode。",
    }
    UltracodeOffFromNextMessage {
        en: "Ultracode will be off from the next message.",
        zh_hant: "從下一則訊息開始不使用 Ultracode。",
    }
    CannotSwitchThisHere {
        en: "This can’t be changed in this chat. Nothing was changed.",
        zh_hant: "這段聊天不能變更這一項，沒有變更。",
    }
    SwitchRefusedElsewhere {
        en: "{name} didn’t accept the change this time. Nothing was changed.",
        zh_hant: "{name} 這次沒有接受，沒有變更。",
    }
    SwitchSourceAway {
        en: "{name} isn’t available right now. Nothing was changed.",
        zh_hant: "{name} 現在不能使用，沒有變更。",
    }
    CommandsNotKnownHere {
        en: "The host can’t tell which commands this chat has. You can still type one and send it.",
        zh_hant: "主機不知道這段聊天有哪些指令。你仍然可以自己輸入並送出。",
    }
    CommandsNotRead {
        en: "Couldn’t read the commands of this chat. You can still type one and send it.",
        zh_hant: "讀不到這段聊天的指令。你仍然可以自己輸入並送出。",
    }
    NothingBesideThisChat {
        en: "No Usage or To-Dos for This Chat",
        zh_hant: "這段聊天沒有用量與待辦",
    }
}

pub fn what_works_without_the_host(needing: &[Text], language: Language) -> String {
    let works = Text::WorksWithoutTheHost.in_language(language);
    let names: Vec<_> = needing
        .iter()
        .map(|name| name.in_language(language))
        .collect();
    let space = match language {
        Language::English => " ",
        Language::TraditionalChinese => "",
    };
    if names.is_empty() {
        return works.to_owned();
    }
    let names = listed_in_a_sentence(&names, language);
    let needs = Text::NeedsTheHost.in_language(language);
    let needs = needs.replace("{names}", &names);
    format!("{needs}{space}{works}")
}

pub fn listed(names: &[&str], language: Language) -> String {
    match language {
        Language::English => in_english(names),
        Language::TraditionalChinese => names.join("、"),
    }
}

pub fn listed_in_a_sentence(names: &[&str], language: Language) -> String {
    match language {
        Language::English => in_english(names),
        Language::TraditionalChinese => in_a_chinese_sentence(names),
    }
}

fn in_a_chinese_sentence(names: &[&str]) -> String {
    let is_latin =
        |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_alphanumeric());
    let after = |name: &str| {
        if is_latin(name.chars().last()) {
            " "
        } else {
            ""
        }
    };
    let before = |name: &str| {
        if is_latin(name.chars().next()) {
            " "
        } else {
            ""
        }
    };
    let told = match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [others @ .., last] => {
            let others = others.join("、");
            format!("{others}{}與{}{last}", after(&others), before(last))
        }
    };
    format!("{}{told}", before(&told))
}

fn in_english(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [one, other] => format!("{one} and {other}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_needs_the_host_is_named_before_what_still_works() {
        let told = |names: &[Text]| {
            [Language::English, Language::TraditionalChinese]
                .map(|language| what_works_without_the_host(names, language))
        };
        let works = [
            "You can change connections, notifications, the name, and the icon now.",
            "連線方式、通知、名稱與圖示現在就能改。",
        ];
        assert_eq!(told(&[]), works);
        assert_eq!(
            told(&[Text::Hosts]),
            [
                format!("Connect to the host to see or change Hosts. {}", works[0]),
                format!("連上主機後才能查看與更改主機。{}", works[1]),
            ]
        );
        assert_eq!(
            told(&[Text::Hosts, Text::Appearance]),
            [
                format!(
                    "Connect to the host to see or change Hosts and Appearance. {}",
                    works[0]
                ),
                format!("連上主機後才能查看與更改主機與外觀。{}", works[1]),
            ]
        );
        let three = told(&[Text::Hosts, Text::Appearance, Text::Notifications]);
        assert!(three[0].contains("change Hosts, Appearance, and Notifications."));
        assert!(three[1].contains("更改主機、外觀與通知。"));
        let shells = told(&[Text::LoginShell, Text::PairedDevices]);
        assert!(shells[1].contains("更改登入 Shell 與已配對裝置。"));
    }
}
