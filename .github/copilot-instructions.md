# GG Launcher - AI Coding Assistant Instructions

## Project Overview

GG Launcher is a modern, lightweight Epic Games Launcher alternative built with **Rust + Tauri** for Linux systems. It integrates with the **Legendary CLI** for authentication and game metadata while handling downloads, verification, and game launching natively in Rust for optimal performance.

**Architecture**: Tauri desktop app with Rust backend + React/TypeScript frontend + Legendary CLI integration

## Core Architecture

### Backend (Rust/Tauri)

- **`src-tauri/src/lib.rs`**: Main application entry point with Tauri setup
- **`src-tauri/src/commands.rs`**: Tauri command handlers bridging frontend/backend
- **`src-tauri/src/models.rs`**: Data structures and types (Game, DownloadProgress, AuthStatus)
- **`src-tauri/src/legendary_binary.rs`**: Legendary CLI wrapper for Epic Games integration
- **`src-tauri/src/downloader.rs`**: High-performance multi-threaded game downloader
- **`src-tauri/src/wine.rs`**: Wine/Proton integration for Windows game launching
- **`src-tauri/src/db.rs`**: SQLite database operations for persistent storage

### Frontend (React/TypeScript)

- **`src/api.ts`**: Tauri API bindings and type definitions
- **`src/context/AppContext.tsx`**: Global React context for state management
- **`src/components/`**: UI components (GameCard, GameLibrary, AuthScreen)
- **`src/main.tsx`**: React application entry point

### Integration Points

- **Legendary CLI**: Handles Epic Games authentication, game metadata, and manifest downloads
- **SQLite Database**: Stores game library, auth status, and user preferences
- **Wine/Proton**: Enables Windows game launching on Linux
- **Tauri API**: Secure IPC between Rust backend and React frontend

## Critical Developer Workflows

### Development Setup

```bash
# Install dependencies
bun install

# Start development server (includes hot reload)
bun run tauri dev

# Build for production
bun run tauri build
```

### Building Legendary CLI

```bash
# Build standalone Legendary executable
python build_legendary.py
```

### Debugging Patterns

- **Frontend**: Use React DevTools + browser console
- **Backend**: Check `src-tauri/src/lib.rs` logs and Tauri dev console
- **Legendary Integration**: Run `legendary --help` to test CLI commands
- **Database**: SQLite files stored in `~/.config/gglauncher/database.db`

## Project-Specific Conventions

### Error Handling

- **Rust**: Use `anyhow::Result<()>` for fallible operations
- **React**: Async operations wrapped in try/catch with user-friendly error messages
- **Tauri Commands**: Return `Result<T, String>` with descriptive error messages
- **Database**: Handle SQLite errors gracefully with meaningful user feedback

### Async Patterns

```rust
// Rust: Use tokio::spawn for background tasks
tokio::spawn(async move {
    // Long-running operation
});

// React: Use async/await in event handlers
const handleAction = async () => {
    try {
        await api.someOperation();
    } catch (error) {
        console.error('Operation failed:', error);
    }
};
```

### State Management

- **Global State**: React Context (`AppContext`) for auth, games, and downloads
- **Local State**: React hooks (`useState`) for component-specific state
- **Database**: SQLite as single source of truth for persistent data
- **Real-time Updates**: Tauri events for download progress and status changes

### Naming Conventions

- **Rust**: `snake_case` for functions/variables, `PascalCase` for types
- **React**: `camelCase` for functions/variables, `PascalCase` for components
- **Database**: `snake_case` table/column names
- **Files**: `kebab-case` for React components, `snake_case` for Rust modules

## Integration Patterns

### Legendary CLI Integration

```rust
// Always check auth status before operations
let auth = legendary_client.check_auth().await?;
if !auth.is_authenticated {
    return Err(anyhow!("Not authenticated with Epic Games"));
}

// Use fallback methods for manifest retrieval
let manifest = legendary_client.get_install_manifest_with_fallbacks(
    &game.namespace,
    &game.catalog_item_id,
    &game.app_name,
    &game.asset_id,
    &game.label_name,
).await?;
```

### Tauri API Communication

```typescript
// Frontend API calls
const result = await invoke('command_name', { param: value });

// Backend command handlers
#[tauri::command]
async fn command_name(param: String) -> Result<ReturnType, String> {
    // Implementation
    Ok(result)
}
```

### Database Operations

```rust
// Always use transactions for multiple operations
let tx = db.begin_transaction().await?;
db.insert_game(&game).await?;
db.save_auth_status(&auth).await?;
tx.commit().await?;
```

### Wine/Proton Integration

```rust
// Check Wine installation before operations
if !wine_manager.check_wine_installation().await? {
    return Err(anyhow!("Wine is not installed"));
}

// Create isolated prefixes per game
let prefix_path = home_dir.join(".wine_prefixes").join(&app_name);
wine_manager.create_wine_prefix(&prefix_path).await?;
```

## Common Development Tasks

### Adding New Tauri Commands

1. Define command in `commands.rs`
2. Add to `invoke_handler!` macro in `lib.rs`
3. Add TypeScript types in `api.ts`
4. Implement frontend API function
5. Update React context if needed

### Adding New Game Features

1. Extend `Game` model in `models.rs`
2. Update database schema in `db.rs`
3. Add Legendary CLI integration in `legendary_binary.rs`
4. Create Tauri command handler
5. Update frontend components and API

### Handling Download States

```rust
// Always emit progress updates for user feedback
let progress = DownloadProgress {
    app_name: app_name.clone(),
    status: DownloadStatus::Downloading,
    // ... other fields
};
app_handle.emit("download-progress", &progress)?;
```

### Authentication Flow

1. Check cached auth status from database
2. Verify with Legendary if cached auth exists
3. Trigger authentication if needed
4. Update database and UI state
5. Load games after successful auth

## Key Files to Reference

- **`src-tauri/src/commands.rs`**: Examples of all Tauri command patterns
- **`src/api.ts`**: Complete API interface definitions
- **`src/context/AppContext.tsx`**: State management patterns
- **`src-tauri/src/models.rs`**: All data structure definitions
- **`src-tauri/src/legendary_binary.rs`**: Legendary CLI integration examples
- **`README.md`**: Project setup and architecture overview

## Testing and Validation

### Manual Testing Checklist

- [ ] Authentication flow works correctly
- [ ] Game library loads and displays properly
- [ ] Downloads start/pause/resume/cancel work
- [ ] Game launching with Wine/Proton succeeds
- [ ] Error states are handled gracefully
- [ ] Database persists data correctly

### Build Validation

```bash
# Test full build process
bun run tauri build

# Verify Legendary CLI integration
python build_legendary.py
./dist/legendary --help
```

## Performance Considerations

- **Downloads**: Use background queue processing to avoid blocking UI
- **Database**: Cache frequently accessed data, use transactions for bulk operations
- **Memory**: Stream large files during downloads, clean up temporary data
- **UI**: Virtualize long game lists, show progress indicators for long operations

## Security Notes

- **Tauri Commands**: All IPC is secure by default, validate inputs
- **File Paths**: Sanitize and validate all file system operations
- **Authentication**: Never log sensitive auth data, use secure storage
- **Network**: Use HTTPS for all external API calls

## Troubleshooting Common Issues

### Legendary CLI Issues

- Ensure `legendary` executable exists and is in PATH
- Check auth status: `legendary auth`
- Verify game library: `legendary list`

### Wine/Proton Issues

- Install Wine: `sudo apt install wine` (Ubuntu/Debian)
- Use Proton from Steam for better compatibility
- Create separate Wine prefixes per game

### Database Issues

- Database location: `~/.config/gglauncher/database.db`
- Reset by deleting database file (will re-sync from Legendary)

### Build Issues

- Clear build cache: `rm -rf src-tauri/target node_modules`
- Reinstall dependencies: `bun install`
- Check Rust toolchain: `rustc --version`

Remember: This codebase prioritizes performance, reliability, and user experience. Always test changes thoroughly, especially those affecting downloads, authentication, or game launching.
