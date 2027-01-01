use crate::support;

use SecretKind::{
    AwsKey, GitHubToken, GitLabToken, GoogleApiKey, HuggingFaceToken, Jwt, NpmToken, Password,
    PrivateKey, SkKey, SlackToken,
};
use purrdr_desktop_core::{
    Action, NewChatAct, NotSent, RequestAct, SecretFinding, SecretKind, ToAttach, Typed, Verdict,
    Viewer,
};
use purrdr_desktop_testing::{Computer, FakeChat, REQUEST_FEATURES, approval, questions};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, opened, outgoing, send, talking, talks_in, write};

fn found(running: &Running) -> Vec<(SecretKind, usize)> {
    let found = running.state().found_secrets();
    let found = found.map_or(&[][..], |found| found);
    found
        .iter()
        .map(|SecretFinding { kind, line, .. }| (*kind, *line))
        .collect()
}

fn token() -> String {
    ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat()
}

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

fn finds(kind: SecretKind, texts: &[&[&str]]) {
    let mut running = talking();
    for text in texts {
        let text = text.concat();
        send(&mut running, &text);
        let kinds: Vec<_> = found(&running).iter().map(|(kind, _)| *kind).collect();
        assert_eq!(kinds, [kind], "{text}");
        running.apply(Action::BackToEditing(Viewer::Main));
    }
    assert!(prompts(&running).is_empty());
}

fn finds_nothing(texts: &[&[&str]]) {
    let mut running = talking();
    for text in texts {
        let text = text.concat();
        send(&mut running, &text);
        assert_eq!(found(&running), [], "{text}");
    }
    assert_eq!(prompts(&running).len(), texts.len());
}

#[test]
fn a_message_with_a_token_waits_until_it_is_sent_anyway() {
    let mut running = talking();
    let message = format!("部署失敗\ntoken 是 {}", token());
    send(&mut running, &message);
    assert_eq!(found(&running), [(GitHubToken, 2)]);
    assert!(prompts(&running).is_empty() && outgoing(&running).is_empty());
    assert_eq!(*running.state().composer().draft, *message);

    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(found(&running), []);
    assert_eq!(prompts(&running), [message]);
    assert_eq!(&*running.state().composer().draft, "");
    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn going_back_keeps_the_text_and_the_next_send_is_checked_again() {
    let mut running = talking();
    send(&mut running, &token());
    running.apply(Action::BackToEditing(Viewer::Main));
    assert_eq!(found(&running), []);
    assert_eq!(*running.state().composer().draft, *token());
    running.apply(Action::SendAnyway(Viewer::Main));
    assert!(prompts(&running).is_empty());

    let chat = opened(&running);
    running.apply(Action::Send(chat));
    assert_eq!(found(&running), [(GitHubToken, 1)]);
    running.apply(Action::BackToEditing(Viewer::Main));
    send(&mut running, "用環境變數");
    assert_eq!(found(&running), []);
    assert_eq!(prompts(&running), ["用環境變數"]);
}

#[test]
fn the_question_goes_away_when_what_it_is_about_does() {
    let mut running = talking();
    send(&mut running, &token());
    open(&mut running, "Release notes");
    assert_eq!(found(&running), []);
    running.apply(Action::SendAnyway(Viewer::Main));
    assert!(prompts(&running).is_empty());

    open(&mut running, "Refund retries");
    let chat = opened(&running);
    running.apply(Action::Send(chat));
    assert_eq!(found(&running), [(GitHubToken, 1)]);
    write(&mut running, "Something else");
    assert_eq!(found(&running), []);
}

#[test]
fn what_cannot_be_sent_is_not_asked_about() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t2", "Release notes")]);
    running.settle();
    send(&mut running, &token());
    assert_eq!(found(&running), []);
}

fn asked(request: Value) -> Running {
    let computer = Computer::new();
    let requests = computer.host.agent_requests();
    requests.can_only(&REQUEST_FEATURES);
    let mut running = Running::with_the_host_of(computer);
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    running.settle();
    open(&mut running, "Refund retries");
    host.agent_requests().opens(request);
    running.settle();
    running.wait(1);
    running
}

fn on_card(running: &mut Running, act: RequestAct) {
    let key = running.state().request().expect("有請求").key;
    running.apply(Action::OnRequest(key, act));
}

fn answers(running: &Running) -> Vec<Value> {
    running.computer.host.agent_requests().answers()
}

#[test]
fn a_reason_is_checked_before_it_answers() {
    let mut running = asked(approval("a", "t1", "command", "deploy"));
    let reason = format!("Use {}", token());
    on_card(&mut running, RequestAct::StartNote(Verdict::Deny));
    on_card(&mut running, RequestAct::WriteNote(Typed::new(&reason)));
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(found(&running), [(GitHubToken, 1)]);
    assert!(answers(&running).is_empty());
    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(found(&running), []);
    assert_eq!(answers(&running)[0]["message"], *reason);
}

#[test]
fn an_answer_in_your_own_words_is_checked() {
    let mut running = asked(questions(
        "q",
        "t1",
        json!([{"question": "Which key?", "multi_select": false, "options": [
            {"label": "The old one"}, {"label": "A new one"},
        ]}]),
    ));
    let write = RequestAct::Write {
        question: 0,
        text: Typed::new(token()),
    };
    on_card(&mut running, write);
    on_card(&mut running, RequestAct::SendAnswers);
    assert_eq!(found(&running), [(GitHubToken, 1)]);
    assert!(answers(&running).is_empty());
    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(answers(&running).len(), 1);
}

#[test]
fn the_first_message_of_a_new_chat_is_checked_before_anything_starts() {
    let mut running = talking();
    running.apply(Action::NewChat);
    let message = Typed::new(token());
    running.apply(Action::OnNewChat(NewChatAct::Write(message)));
    running.apply(Action::OnNewChat(NewChatAct::Start));
    assert_eq!(found(&running), [(GitHubToken, 1)]);
    let host = running.computer.host.clone();
    assert!(host.asked_to("agent.start").is_empty());
    running.apply(Action::SendAnyway(Viewer::Main));
    running.settle();
    assert_eq!(found(&running), []);
    assert_eq!(host.asked_to("agent.start").len(), 1);
}

#[test]
fn what_was_found_stays_out_of_debug_text_and_settings() {
    let mut running = talking();
    send(&mut running, &token());
    let told = format!("{:?}{}", running.state(), running.settings());
    assert!(!told.contains("8fK2mQ9x"), "{told}");
}

#[test]
fn each_line_is_told_with_each_kind_once() {
    let mut running = talking();
    let text = format!(
        "部署失敗\ntoken 是 {}\n\n\nDB_PASSWORD=hunter2024 password=again99",
        token()
    );
    send(&mut running, &text);
    assert_eq!(found(&running), [(GitHubToken, 2), (Password, 5)]);
}

#[test]
fn private_keys_are_found() {
    finds(
        PrivateKey,
        &[
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "RSA PRIVATE KEY-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "OPENSSH PRIVATE KEY-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "EC PRIVATE KEY-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "PRIVATE KEY-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "ENCRYPTED PRIVATE KEY-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
            &[
                "金鑰如下\n",
                "-----BEGIN ",
                "PGP PRIVATE KEY BLOCK-----",
                "\nMIIEpAIBAAKCAQEA\n",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_private_keys_is_sent() {
    finds_nothing(&[
        &["-----BEGIN PUBLIC KEY-----"],
        &["-----BEGIN CERTIFICATE-----"],
        &[
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl ray@mac",
        ],
        &["請幫我產生一把 private key"],
    ]);
}

#[test]
fn github_tokens_are_found() {
    finds(
        GitHubToken,
        &[
            &["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"],
            &["token: gh", "o_", "abcdefghijklmnopqrstuvwxyzABCDEFGH1234"],
            &["gh", "s_", "16C7e42F292c6912E7710c838347Ae178B4a"],
            &[
                "github",
                "_pat_",
                "11ABCDEFG0123456789abcdefghijklmnopqrstuvwxyz",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_github_tokens_is_sent() {
    finds_nothing(&[
        &["gh", "p_", "short123"],
        &["設定 ghp_ 開頭的 token"],
        &["github_pat_ 是 fine-grained token 的前綴"],
    ]);
}

#[test]
fn sk_keys_are_found() {
    finds(
        SkKey,
        &[
            &[
                "OPENAI_API_KEY: ",
                "sk",
                "-proj-",
                "Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z",
            ],
            &["sk", "-ant-api03-", "Zx9Yw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Hg0Fe"],
            &["sk", "-", "4f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c"],
            &["sk", "_live_", "51HqLyjWDarjtT1zdp7dc2a3b4c5d6e7"],
            &["rk", "_live_", "51HqLyjWDarjtT1zdp7dc2a3b4c5d6e7"],
            &[
                "STRIPE_KEY=",
                "rk",
                "_test_",
                "51HqLyjWDarjtT1zdp7dc2a3b4c5d6e7",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_sk_keys_is_sent() {
    finds_nothing(&[
        &["pip install scikit-learn sk-video"],
        &["sk-1234"],
        &["sk-this-is-not-really-a-key-at-all"],
        &["desk-0123456789abcdefghijklmnop"],
        &["rk_live_ 是 Stripe restricted key 的前綴"],
        &["rk_live_1234"],
        &["work_live_0123456789abcdefghijklmnop"],
    ]);
}

#[test]
fn gitlab_tokens_are_found() {
    finds(
        GitLabToken,
        &[
            &["gl", "pat-", "abcdEFGH1234ijklMNOP5678"],
            &["token: gl", "pat-", "xY7_aB3-cD9eF2gH4iJ6"],
        ],
    );
}

#[test]
fn what_only_looks_like_gitlab_tokens_is_sent() {
    finds_nothing(&[
        &["gl", "pat-", "short1"],
        &["glpat- 是 GitLab personal access token 的前綴"],
        &["xgl", "pat-", "abcdEFGH1234ijklMNOP5678"],
    ]);
}

#[test]
fn npm_tokens_are_found() {
    finds(
        NpmToken,
        &[
            &["np", "m_", "aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789"],
            &[
                "//registry.npmjs.org/:_authToken=np",
                "m_",
                "aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_npm_tokens_is_sent() {
    finds_nothing(&[
        &["np", "m_", "short"],
        &["npm_config_cache 是環境變數"],
        &["my", "np", "m_", "aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789"],
        &["np", "m_", "aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789ABCD"],
    ]);
}

#[test]
fn hugging_face_tokens_are_found() {
    finds(
        HuggingFaceToken,
        &[
            &["h", "f_", "aBcDeFgHiJkLmNoPqRsTuVwXyZaBcDeFgH"],
            &["HF_TOKEN=h", "f_", "aBcDeFgHiJkLmNoPqRsTuVwXyZaBcDeFgHiJk"],
        ],
    );
}

#[test]
fn what_only_looks_like_hugging_face_tokens_is_sent() {
    finds_nothing(&[
        &["h", "f_", "short"],
        &["hf_ 開頭的是 Hugging Face token"],
        &["shf", "_", "aBcDeFgHiJkLmNoPqRsTuVwXyZaBcDeFgH"],
        &["hf_hub_download"],
    ]);
}

#[test]
fn aws_keys_are_found() {
    finds(
        AwsKey,
        &[
            &["AK", "IA", "IOSFODNN7EXAMPLE"],
            &["AS", "IA", "ZX3Q7RL2M5N8P0K4"],
            &[
                "aws_secret_access_key = ",
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCY",
                "EXAMPLEKEY",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_aws_keys_is_sent() {
    finds_nothing(&[
        &["AKIA1234"],
        &["akiaiosfodnn7example"],
        &["AK", "IA", "IOSFODNN7EXAMPLEEXTRA"],
        &["aws_secret_access_key = <your secret>"],
    ]);
}

#[test]
fn slack_tokens_are_found() {
    finds(
        SlackToken,
        &[
            &[
                "xo",
                "xb-",
                "2233445566-7788990011-AbCdEfGhIjKlMnOpQrStUvWx",
            ],
            &[
                "xo",
                "xp-",
                "1234567890-0987654321-1122334455-abcdef0123456789",
            ],
            &[
                "https://hooks.slack.com/services/",
                "T01ABCDEF/B02GHIJKL/",
                "aBcDeFgHiJkLmNoPqRsTuVwX",
            ],
        ],
    );
}

#[test]
fn what_only_looks_like_slack_tokens_is_sent() {
    finds_nothing(&[
        &["xoxb-123"],
        &["請看 https://api.slack.com/authentication/token-types"],
    ]);
}

#[test]
fn what_only_looks_like_google_api_keys_is_sent() {
    finds_nothing(&[
        &["AIzaShort"],
        &["AI", "za", "SyDdI0hCZtE6vySjMm-WEfRq3CPzqKqqsHIextra"],
    ]);
}

#[test]
fn what_only_looks_like_jwts_is_sent() {
    finds_nothing(&[
        &["ey", "JhbGciOiJIUzI1NiJ9", ".ey", "JzdWIiOiIxMjM0In0"],
        &["version.1.2.3.4.5"],
        &["abcdefghijkl.mnopqrstuvwx.yzABCDEFGHIJ"],
    ]);
}

#[test]
fn passwords_are_found() {
    finds(
        Password,
        &[
            &["DB_PASSWORD=hunter2024"],
            &["mysql -u root password=S3cr3t!"],
            &["passwd = 'correct-horse'"],
            &[r#"{"password": "p@ssw0rd!"}"#],
            &["pwd=Tr0ub4dor"],
        ],
    );
}

#[test]
fn what_only_looks_like_passwords_is_sent() {
    finds_nothing(&[
        &["password="],
        &["password=$DB_PASSWORD"],
        &["password=${PASSWORD}"],
        &["password=<your password>"],
        &["password=****"],
        &["forgot password? reset it"],
        &["password: please reset it"],
        &["if password == expected"],
    ]);
}

#[test]
fn google_api_keys_are_found() {
    finds(
        GoogleApiKey,
        &[&["key: ", "AI", "za", "SyDdI0hCZtE6vySjMm-WEfRq3CPzqKqqsHI"]],
    );
}

#[test]
fn jwts_are_found() {
    finds(
        Jwt,
        &[&[
            "Authorization: Bearer ey",
            "JhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9",
            ".ey",
            "JzdWIiOiIxMjM0NTY3ODkwIn0",
            ".SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        ]],
    );
}

#[test]
fn an_ordinary_message_is_sent() {
    finds_nothing(&[&["幫 CSV 匯出加上引號處理，然後跑 swift test"]]);
}

#[test]
fn two_windows_can_warn_at_once() {
    let mut running = talking();
    let refunds = opened(&running);
    running.apply(Action::OpenChatWindow(refunds.clone()));
    running.apply(Action::LookAtChatWindow(Some(refunds.clone())));
    send(&mut running, &format!("One {}", token()));
    open(&mut running, "Release notes");
    running.apply(Action::LookAtChatWindow(None));
    send(&mut running, &format!("Two {}", token()));
    let window = Viewer::Window(refunds);
    let is_warned = |running: &Running, viewer: &Viewer| {
        let view = running.state().view(viewer).expect("視窗");
        view.findings.is_some()
    };
    assert!(is_warned(&running, &window) && is_warned(&running, &Viewer::Main));

    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(prompts(&running), [format!("Two {}", token())]);
    assert!(is_warned(&running, &window));
    running.apply(Action::BackToEditing(window.clone()));
    assert!(!is_warned(&running, &window));
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn a_file_added_after_the_warning_is_not_sent_unseen() {
    let mut running = talking();
    send(&mut running, &token());
    let chat = opened(&running);
    let pasted = ToAttach::Pasted {
        name: "Pasted image.png".into(),
        content: b"picture".to_vec(),
    };
    running.apply(Action::Attach(chat, pasted));
    assert!(running.state().found_secrets().is_none());
    running.apply(Action::SendAnyway(Viewer::Main));
    assert!(prompts(&running).is_empty());
}

#[test]
fn what_i_was_asked_about_does_not_go_to_another_conversation() {
    for (at_first, then) in [
        ("at-first", &["another-conversation"][..]),
        ("", &["begun-meanwhile", "another-conversation"]),
    ] {
        let mut running = talking();
        talks_in(&mut running, "claude", at_first);
        send(&mut running, &token());
        for conversation in then {
            assert_eq!(found(&running), [(GitHubToken, 1)]);
            talks_in(&mut running, "claude", conversation);
        }
        assert_eq!(found(&running), []);
        let composer = running.state().composer();
        assert_eq!(composer.refused, Some(NotSent::ChatChanged));
        assert_eq!(*composer.draft, *token());
        running.apply(Action::SendAnyway(Viewer::Main));
        assert!(prompts(&running).is_empty());

        let chat = opened(&running);
        running.apply(Action::Send(chat));
        running.apply(Action::SendAnyway(Viewer::Main));
        assert_eq!(prompts(&running), [token()]);
        assert_eq!(running.state().composer().refused, None);
    }
}
