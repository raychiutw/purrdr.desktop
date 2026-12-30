# 把主機上的檔案拖到電腦

查證日期:2026-12-30。對應 purrdr.desktop#133,規格是 #77。

**標記**

- 【執行】用拋棄式小程式實際執行過(Intel Mac,macOS 15.8.3)。
- 【原始碼】讀套件原始碼得到的,沒有執行。
- 【文件】官方文件。
- 【未確認】還不知道。

問題是:檔案還在主機上,放開滑鼠才下載。所以拖出去的當下,這台電腦還沒有檔案,要靠系統的「延後提供內容」。

## 結論

| 系統 | 能不能拖出去 | 做法 |
|---|---|---|
| macOS | 可以,要自己接系統的拖曳 | `NSFilePromiseProvider`;真的拖到 Finder 【未確認】 |
| Windows | 這次不做 | 改用右鍵「下載…」 |
| Linux | 做不到 | 改用右鍵「下載…」 |

- 三個系統的右鍵選單都有「下載⋯」,拖曳只是另一種方式。
- GPUI 自己的拖出功能不能用:它只能拖已經在這台電腦上的檔案。
- 不必改 GPUI。macOS 的程式放在自己的系統轉接層,核心只負責「把這幾個項目下載到這個位置」。

## GPUI 0.3.0

- `on_drag(..).external_drag_payload(..)` 在滑鼠離開視窗時問一次要拖什麼,型別只有 `ExternalDragPayload::Files`,內容是這台電腦上的路徑。沒有延後提供內容的介面。【原始碼】
- macOS 用 `beginDraggingSessionWithItems` 送出 `NSURL`;Linux 只有 Wayland,送出 `text/uri-list`。Windows 與 X11 沒有實作,回傳 `false`。【原始碼】
- 先下載再拖不可行:問的當下就要給路徑,不能等網路;使用者放棄拖曳時也已經用掉流量。
- 拖進來三個系統都有(`ExternalPaths`、`FileDropEvent`)。【原始碼】

## macOS

系統的做法是檔案承諾:拖曳時只說檔名與種類,放下之後系統才給位置,由程式寫入([NSFilePromiseProvider][m-promise])。【文件】

接法:

1. 滑鼠離開視窗、GPUI 來問要拖什麼時,由轉接層用同一個滑鼠事件開始自己的拖曳,回答 GPUI「沒有」,再結束 GPUI 的拖曳。
2. 每個項目一個 `NSFilePromiseProvider`;資料夾用 `public.folder`,檔案用副檔名對應的種類,查不到時用 `public.data`。
3. 系統給位置之後,在背景佇列等下載完成;失敗時回報 `NSError`,Finder 自己會顯示。
4. 需要 `objc2-app-kit` 的 `NSFilePromiseProvider`、`NSDraggingSession`、`NSDraggingItem`、`NSDraggingSource`、`NSPasteboard` 等功能。

小程式的結果【執行】:

- 承諾可以放上剪貼板。放上去與取消時,都沒有來要內容,所以不會白白下載。
- 從一般剪貼板用 `NSFilePromiseReceiver` 接收,不會來要內容,也沒有檔案。要用真的拖曳才能確認。

【未確認】:真的拖到 Finder 與其他 App 之後有沒有拿到檔案、下載失敗時對方怎麼顯示。這要操作滑鼠與全系統共用的拖曳剪貼板,會打斷正在用這台電腦的人,所以沒有做,列在[手動檢查](../manual-checks.md)。

## Windows

系統的做法是 `DoDragDrop` 加上 `CFSTR_FILEDESCRIPTOR` 與 `CFSTR_FILECONTENTS`,內容用 `IStream` 給([Shell Clipboard Formats][w-formats])。【文件】

- GPUI 沒有拖出功能,`DoDragDrop` 會佔住主執行緒直到放開,和 GPUI 的事件迴圈能不能一起運作【未確認】。
- 目前沒有可以執行的 Windows 環境,寫了也無法確認。照票上的替代方式,只提供「下載…」。

## Linux

- Wayland 開始拖曳要用 GPUI 手上的 `wl_seat` 與按下滑鼠時的序號,外面拿不到。【原始碼】
- X11 要自己做整套 XDND 的來源端,GPUI 沒有。延後提供檔案的格式是 `XdndDirectSave`,支援的檔案管理員不一致【未確認】。
- 只提供「下載…」。

[m-promise]: https://developer.apple.com/documentation/appkit/nsfilepromiseprovider
[w-formats]: https://learn.microsoft.com/windows/win32/shell/clipboard
