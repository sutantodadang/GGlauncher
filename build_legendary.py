#!/usr/bin/env python3
"""
PyInstaller build script for Legendary
Creates a standalone executable from the legendary Python application
"""

import sys
import subprocess
from pathlib import Path


def install_dependencies():
    """Install required dependencies for building"""
    print("Installing dependencies...")
    subprocess.run([sys.executable, "-m", "pip", "install", "pyinstaller"], check=True)
    subprocess.run(
        [sys.executable, "-m", "pip", "install", "-r", "legendary/requirements.txt"],
        check=True,
    )


def build_legendary():
    """Build legendary as a standalone executable"""
    legendary_dir = Path(__file__).parent / "legendary"

    # PyInstaller command
    cmd = [
        sys.executable,
        "-m",
        "pyinstaller",
        "--onefile",  # Create a single executable file
        "--name",
        "legendary",
        "--distpath",
        "../dist",  # Output to parent dist directory
        "--workpath",
        "../build",  # Work directory
        "--clean",  # Clean cache and temporary files
        # Include necessary data files
        "--add-data",
        f"{legendary_dir}/assets;assets",
        # Entry point
        f"{legendary_dir}/cli.py",
    ]

    print("Building legendary executable...")
    print(f"Command: {' '.join(cmd)}")

    result = subprocess.run(cmd, cwd=str(legendary_dir), check=True)
    return result.returncode == 0


def main():
    """Main build function"""
    print("Building Legendary as standalone executable...")

    try:
        # Install dependencies
        install_dependencies()

        # Build the executable
        if build_legendary():
            print("✅ Legendary executable built successfully!")
            print("📁 Executable location: ../dist/legendary.exe")
            return 0
        else:
            print("❌ Failed to build legendary executable")
            return 1

    except subprocess.CalledProcessError as e:
        print(f"❌ Build failed: {e}")
        return 1
    except Exception as e:
        print(f"❌ Unexpected error: {e}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
