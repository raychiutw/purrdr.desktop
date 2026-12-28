# 詞彙

桌面版的畫面、文件與程式用這裡的詞。定義只寫在擁有它的 repo;這裡引用,不重抄。

## 引用自其他 repo

| 詞 | 定義在 |
|---|---|
| 主機、連線方式、目前使用、優先序、自動備援、備援中、加為連線方式、中繼模式 | [purrdr.ios 的 GLOSSARY.md](https://github.com/raychiutw/purrdr.ios/blob/master/GLOSSARY.md) |
| 主機服務、主機 ID、主機橋接、中繼服務、HTTPS 位址、配對碼、驗證碼、裝置權杖、已配對裝置 | [purrdr.host 的 GLOSSARY.md](https://github.com/raychiutw/purrdr.host/blob/master/GLOSSARY.md) |

程式裡的名稱:

| 詞 | 程式 |
|---|---|
| 連線方式 | `ConnectionMethod`;一台主機的全部是 `Connections`,順序就是優先序 |
| 連線方式的種類 | `ConnectionKind` |
| 目前使用 | `Connections::current` |
| 主機 ID | `HostServiceId`;`HostId` 是這台電腦給主機的編號,不是主機 ID |

## 桌面版自己的詞

**登入資料**:
一種連線方式配對之後拿到的憑證,存在系統的密碼儲存區。每一種連線方式各有一份。
_避免_:密碼、帳號

**這台電腦**:
連線方式的一種,連到和桌面版裝在同一台電腦上的主機服務,不經網路。
_避免_:本機、localhost

**留在主機上**:
桌面版已經刪掉登入資料,但沒能請主機一併移除,所以主機的已配對裝置裡可能還有這台電腦。
