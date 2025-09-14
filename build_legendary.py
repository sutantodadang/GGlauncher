#!/usr/bin/env python3
"""
PyInstaller build script for Legendary
Creates standalone executables for multiple platforms:
- Windows: legendary-x86_64-pc-windows-msvc.exe
- macOS: legendary-x86_64-apple-darwin
- Linux: legendary-x86_64-unknown-linux-gnu
"""

import sys
import subprocess
import platform
from pathlib import Path
import argparse


def install_dependencies():
    """Install required dependencies for building"""
    print("📦 Installing dependencies...")
    subprocess.run([sys.executable, "-m", "pip", "install", "pyinstaller"], check=True)
    subprocess.run(
        [sys.executable, "-m", "pip", "install", "-r", "legendary/requirements.txt"],
        check=True,
    )


def get_platform_info():
    """Get current platform information"""
    system = platform.system().lower()
    machine = platform.machine().lower()

    if system == "windows":
        return "windows", f"{machine}-pc-windows-msvc"
    elif system == "darwin":
        return "macos", f"{machine}-apple-darwin"
    elif system == "linux":
        return "linux", f"{machine}-unknown-linux-gnu"
    else:
        return system, f"{machine}-unknown-{system}"


def build_for_platform(target_platform, target_arch="x86_64"):
    """Build legendary for a specific platform"""
    legendary_dir = Path(__file__).parent / "legendary"
    dist_dir = Path(__file__).parent / "dist"

    # Create dist directory if it doesn't exist
    dist_dir.mkdir(exist_ok=True)

    # Platform-specific configurations
    platform_configs = {
        "windows": {
            "name": f"legendary-{target_arch}-pc-windows-msvc",
            "extension": ".exe",
            "icon": str(legendary_dir / "assets" / "windows_icon.ico"),
            "hidden_imports": [
                "_ssl",
                "ssl",
                "cryptography",
                "cryptography.hazmat.backends.openssl",
            ],
        },
        "macos": {
            "name": f"legendary-{target_arch}-apple-darwin",
            "extension": "",
            "hidden_imports": [
                "_ssl",
                "ssl",
                "cryptography",
                "cryptography.hazmat.backends.openssl",
            ],
        },
        "linux": {
            "name": f"legendary-{target_arch}-unknown-linux-gnu",
            "extension": "",
            "hidden_imports": [
                "_ssl",
                "ssl",
                "cryptography",
                "cryptography.hazmat.backends.openssl",
            ],
        },
    }

    if target_platform not in platform_configs:
        print(f"❌ Unsupported platform: {target_platform}")
        return False

    config = platform_configs[target_platform]
    executable_name = config["name"] + config["extension"]

    print(f"🔨 Building Legendary for {target_platform} ({target_arch})...")
    print(f"📁 Output: {dist_dir / executable_name}")

    # Base PyInstaller command
    cmd = [
        "pyinstaller",  # Use direct pyinstaller command
        "--onefile",  # Create a single executable file
        "--name",
        config["name"],
        "--distpath",
        str(dist_dir),
        "--workpath",
        str(Path(__file__).parent / "build"),
        "--clean",  # Clean cache and temporary files
        "--noconfirm",  # Don't ask for confirmation
    ]

    # Add platform-specific options
    if target_platform == "windows" and Path(config["icon"]).exists():
        cmd.extend(["--icon", config["icon"]])

    if target_platform == "macos":
        cmd.extend(
            [
                "--target-architecture",
                target_arch,
                "--osx-bundle-identifier",
                "io.legendary.cli",
            ]
        )

    # Add hidden imports for all platforms
    for hidden_import in config["hidden_imports"]:
        cmd.extend(["--hidden-import", hidden_import])

    # Add data files
    assets_dir = legendary_dir / "assets"
    if assets_dir.exists():
        if target_platform == "windows":
            cmd.extend(["--add-data", f"{assets_dir};assets"])
        else:  # macOS and Linux
            cmd.extend(["--add-data", f"{assets_dir}:assets"])

    # Add the main script
    cmd.append(str(legendary_dir / "legendary" / "cli.py"))

    print(f"⚡ Command: {' '.join(cmd)}")

    try:
        subprocess.run(cmd, cwd=str(legendary_dir), check=True)
        print(f"✅ Successfully built {executable_name}")
        return True
    except subprocess.CalledProcessError as e:
        print(f"❌ Failed to build for {target_platform}: {e}")
        return False


def build_all_platforms():
    """Build for all supported platforms"""
    print("🌍 Building Legendary for all platforms...")

    platforms = ["windows", "macos", "linux"]
    results = {}

    for platform_name in platforms:
        print(f"\n{'=' * 50}")
        print(f"Building for {platform_name.upper()}")
        print(f"{'=' * 50}")

        success = build_for_platform(platform_name)
        results[platform_name] = success

    print(f"\n{'=' * 50}")
    print("BUILD SUMMARY")
    print(f"{'=' * 50}")

    for platform_name, success in results.items():
        status = "✅ SUCCESS" if success else "❌ FAILED"
        print(f"{platform_name.upper():<10}: {status}")

    successful_builds = sum(results.values())
    total_builds = len(results)

    if successful_builds == total_builds:
        print(f"\n🎉 All {total_builds} platform builds completed successfully!")
        return True
    else:
        print(f"\n⚠️  {successful_builds}/{total_builds} builds completed successfully")
        return successful_builds > 0


def build_current_platform():
    """Build for the current platform only"""
    current_platform, _ = get_platform_info()
    print(f"🏠 Building for current platform: {current_platform}")

    return build_for_platform(current_platform)


def main():
    """Main build function"""
    parser = argparse.ArgumentParser(
        description="Build Legendary CLI for multiple platforms"
    )
    parser.add_argument(
        "--platform",
        choices=["windows", "macos", "linux", "all", "current"],
        default="current",
        help="Target platform(s) to build for",
    )
    parser.add_argument(
        "--arch", default="x86_64", help="Target architecture (default: x86_64)"
    )
    parser.add_argument(
        "--skip-deps", action="store_true", help="Skip installing dependencies"
    )

    args = parser.parse_args()

    print("🔨 Legendary Cross-Platform Build Tool")
    print("=" * 40)

    try:
        # Install dependencies unless skipped
        if not args.skip_deps:
            install_dependencies()
        else:
            print("⏭️  Skipping dependency installation")

        # Build based on platform choice
        if args.platform == "all":
            success = build_all_platforms()
        elif args.platform == "current":
            success = build_current_platform()
        else:
            success = build_for_platform(args.platform, args.arch)

        if success:
            print("\n✅ Build process completed successfully!")
            print("📁 Check the 'dist' directory for the executables")
            return 0
        else:
            print("\n❌ Build process failed")
            return 1

    except subprocess.CalledProcessError as e:
        print(f"❌ Build failed: {e}")
        return 1
    except Exception as e:
        print(f"❌ Unexpected error: {e}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
