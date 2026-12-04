# Google OAuth setup (required)

StorByte talks to Google Drive **directly from your PC**. You need your own Google Cloud OAuth client.

## 1. Create a Google Cloud project

1. Open [Google Cloud Console](https://console.cloud.google.com/)
2. Create a project (e.g. `StorByte`)
3. **APIs & Services → Library** → enable **Google Drive API**

## 2. Configure the OAuth consent screen

1. **APIs & Services → OAuth consent screen**
2. User type: **External** (or Internal if Workspace-only)
3. App name: `StorByte`
4. Add your email as developer / test user
5. Scopes (add while editing):
  - `https://www.googleapis.com/auth/drive`
  - `https://www.googleapis.com/auth/userinfo.email`
  - `openid`
6. While developing, keep the app in **Testing** and add your Gmail as a **Test user**

## 3. Create a Desktop OAuth client

1. **APIs & Services → Credentials → Create credentials → OAuth client ID**
2. Application type: **Desktop app**
3. Name: `StorByte Desktop`
4. Copy **Client ID** and **Client secret**

## 4. Redirect URI

StorByte uses a local loopback listener:

```text
[http://127.0.0.1:17832/oauth/callback](http://127.0.0.1:17832/oauth/callback)