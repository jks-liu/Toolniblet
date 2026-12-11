## 2026年12月3日

实现此软件，建议使用tauri框架。

- WinNymio的非最大化窗口，title显示在边框外。
- 显示在边框内的title，当鼠标放到上面时移到其它地方（比如边框右上角）。

## 2026年12月10日

使用github ci，在看到形如releases/vx.x.x的tag时自动编译发布。
写一个类似下面的version bump脚本。这是我从其它项目复制的，不一定要使用npm。
```
# 0.1.1 -> 0.1.2 (default)
npm run version:bump

# Bump and build the Tauri installer/application
npm run version:bump -- patch --build

# Or choose the release level explicitly
npm run version:bump -- minor
npm run version:bump -- major

# Or set an exact version
npm run version:bump -- 1.0.0

# Explicitly skip the build (the default behavior)
npm run version:bump -- patch --no-build

# Show the current synchronized version without changing files
npm run version:bump -- current
```
添加i18n支持，先支持中英。

