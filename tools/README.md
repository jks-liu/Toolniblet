# 辅助工具

在仓库根目录执行 `powershell -ExecutionPolicy Bypass -File tools/New-AppIcon.ps1`，用 Windows 自带的 System.Drawing 重新生成安装程序和托盘使用的图标。

## 版本管理

在仓库根目录执行以下命令。脚本同步 npm、Tauri、Cargo 的项目版本和锁文件。写入前会检查各处版本是否一致。

```powershell
npm run version:bump
npm run version:bump -- patch --build
npm run version:bump -- minor
npm run version:bump -- major
npm run version:bump -- 1.0.0
npm run version:bump -- patch --no-build
npm run version:bump -- current
```

默认递增补丁版本并跳过构建。`--build` 需要先执行 `npm ci` 并准备 Windows 构建工具。构建失败时保留已同步的新版本，可修复构建问题后执行 `npm run build`。也可以直接调用 `node tools/version.mjs` 并传入同样的参数。
