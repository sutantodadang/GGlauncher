# GG Launcher - Epic Games Launcher Alternative

A modern, lightweight Epic Games Launcher alternative built with **Rust + Tauri** for Linux systems. This launcher integrates with the **Legendary CLI** for authentication and game metadata while handling downloads, verification, and game launching natively in Rust for optimal performance.

## Features

- 🔐 **Epic Games Authentication** - Secure login via Legendary CLI
- 📚 **Game Library Management** - Browse and manage your Epic Games library
- ⬇️ **High-Performance Downloads** - Multi-threaded Rust downloader with resume support
- 🎮 **Wine/Proton Integration** - Launch Windows games on Linux
- 📊 **Real-time Progress** - Live download progress with speed and ETA
- 🗄️ **Local Database** - SQLite storage for game metadata and settings
- 🖥️ **Modern UI** - React frontend with Tauri integration

## Prerequisites

1. **Legendary CLI** - Install from [legendary-gl/legendary](https://github.com/derrod/legendary)
   ```bash
   pip install legendary-gl
   ```

2. **Wine or Proton** - For running Windows games
   ```bash
   # Ubuntu/Debian
   sudo apt install wine
   
   # Arch Linux
   sudo pacman -S wine
   
   # Or use Steam Proton (recommended)
   ```

3. **Rust** - For building the application
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

4. **Node.js/Bun** - For frontend development
   ```bash
   # Install Bun (recommended)
   curl -fsSL https://bun.sh/install | bash
   ```

## Project Structure

```
GGlauncher/
├── src-tauri/                 # Rust backend
│   ├── src/
│   │   ├── models.rs         # Data structures and types
│   │   ├── legendary.rs      # Legendary CLI wrapper
│   │   ├── downloader.rs     # High-performance game downloader
│   │   ├── wine.rs           # Wine/Proton integration
│   │   ├── db.rs             # SQLite database operations
│   │   ├── commands.rs       # Tauri command handlers
│   │   ├── lib.rs            # Main application entry
│   │   └── main.rs           # Binary entry point
│   ├── Cargo.toml            # Rust dependencies
│   └── tauri.conf.json       # Tauri configuration
├── src/                      # React frontend
│   ├── components/           # UI components
│   │   ├── AuthScreen.tsx    # Authentication UI
│   │   ├── GameCard.tsx      # Individual game display
│   │   └── GameLibrary.tsx   # Main game library view
│   ├── context/
│   │   └── AppContext.tsx    # Global app state management
│   ├── api.ts                # Tauri API bindings
│   ├── App.tsx               # Main App component
│   └── main.tsx              # React entry point
├── package.json              # Frontend dependencies
└── README.md                 # This file
```

## Development Setup

1. **Clone the repository**
   ```bash
   git clone <your-repo-url>
   cd GGlauncher
   ```

2. **Install dependencies**
   ```bash
   # Frontend dependencies
   bun install
   
   # Rust dependencies will be handled by Cargo
   ```

3. **Start development server**
   ```bash
   bun run tauri dev
   ```

## Building for Production

```bash
# Build optimized version
bun run tauri build
```

The built application will be in `src-tauri/target/release/`.

## Architecture Overview

### Backend (Rust)

- **`legendary.rs`** - Wraps Legendary CLI commands for authentication and metadata
- **`downloader.rs`** - Async multi-threaded downloader with progress tracking
- **`wine.rs`** - Manages Wine/Proton installations and game launching
- **`db.rs`** - SQLite database for persistent storage
- **`commands.rs`** - Tauri command handlers bridging frontend and backend

### Frontend (React + TypeScript)

- **Modern React** with hooks and context for state management
- **Tauri API integration** for backend communication
- **Real-time progress updates** via Tauri events
- **Responsive design** optimized for desktop use

### Data Flow

1. **Authentication**: Frontend → Tauri → Legendary CLI → Epic Games
2. **Game Library**: Legendary CLI → Parse JSON → SQLite → Frontend
3. **Downloads**: Legendary manifest → Rust downloader → Progress events → Frontend
4. **Game Launch**: Frontend → Wine/Proton wrapper → Game executable

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
