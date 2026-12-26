#!/usr/bin/env python3
"""
RL-Swapper Key Extractor and Updater Tool

This script helps you:
1. Extract AES-256 keys from Rocket League game files
2. Update keys.txt and keys_map.json with new items
3. Generate item entries for items.json

Usage:
    python rl_key_extractor.py --extract <path_to_RocketLeague>
    python rl_key_extractor.py --update-keys <new_keys.txt>
    python rl_key_extractor.py --analyze <path_to_RL-Swapper>
"""

import json
import base64
import hashlib
import os
import sys
import struct
import argparse
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Set
import re

# Rocket League package file signature
UPK_MAGIC = b'\x9E\x2E\x52\x4C'  # .RL
UE3_PACKAGE_MAGIC = b'\x50\x43\x45\x00'  # 'PCE\x00'


class AESKeyExtractor:
    """Extracts AES-256 keys from Rocket League .upk files"""
    
    # Common key patterns used in RL
    KNOWN_KEYS = []
    
    def __init__(self, keys_txt_path: Optional[str] = None):
        self.extracted_keys: Dict[str, bytes] = {}
        self.key_to_package: Dict[str, str] = {}
        # Load existing keys from keys.txt if provided
        if keys_txt_path:
            self.load_existing_keys(keys_txt_path)
    
    def load_existing_keys(self, keys_txt_path: str):
        """Load existing keys from keys.txt file"""
        keys_path = Path(keys_txt_path)
        if keys_path.exists():
            with open(keys_path, 'r') as f:
                for line in f:
                    key_b64 = line.strip()
                    if key_b64:
                        # Try the full line first: valid base64 keys may contain "//"
                        try:
                            key_bytes = base64.b64decode(key_b64)
                            self.KNOWN_KEYS.append(key_bytes)
                            continue
                        except:
                            pass
                        # Fall back to stripping a trailing "#" or "//" comment
                        key_b64 = key_b64.split('#')[0].split('//')[0].strip()
                        if not key_b64:
                            continue
                        try:
                            key_bytes = base64.b64decode(key_b64)
                            self.KNOWN_KEYS.append(key_bytes)
                        except:
                            pass
            print(f"Loaded {len(self.KNOWN_KEYS)} existing keys from {keys_txt_path}")
        
    def is_valid_upk(self, filepath: Path) -> bool:
        """Check if file is a valid Unreal Package"""
        try:
            with open(filepath, 'rb') as f:
                magic = f.read(4)
                return magic == UPK_MAGIC or magic == UE3_PACKAGE_MAGIC
        except:
            return False
    
    def decrypt_header_ecb(self, data: bytes, key: bytes) -> bytes:
        """Decrypt header using AES-256 ECB mode"""
        try:
            from Crypto.Cipher import AES
            if len(key) != 32:
                return b''
            cipher = AES.new(key, AES.MODE_ECB)
            # Align to 16-byte boundary
            aligned_len = len(data) & ~15
            if aligned_len == 0:
                return b''
            return cipher.decrypt(data[:aligned_len])
        except ImportError:
            print("Install pycryptodome: pip install pycryptodome")
            sys.exit(1)
    
    def decrypt_header_ctr(self, data: bytes, key: bytes, nonce: bytes) -> bytes:
        """Decrypt header using AES-256 CTR mode"""
        try:
            from Crypto.Cipher import AES
            if len(key) != 32 or len(nonce) != 8:
                return b''
            cipher = AES.new(key, AES.MODE_CTR, nonce=nonce + b'\x00' * 8)
            return cipher.decrypt(data)
        except ImportError:
            print("Install pycryptodome: pip install pycryptodome")
            sys.exit(1)
    
    def is_valid_decrypted_header(self, data: bytes) -> bool:
        """Check if decrypted data looks like a valid UE3 package header"""
        if len(data) < 64:
            return False
        # Check for valid name count and export count
        try:
            name_count = struct.unpack('<i', data[8:12])[0]
            export_count = struct.unpack('<i', data[12:16])[0]
            return 0 < name_count < 100000 and 0 < export_count < 100000
        except:
            return False

    def extract_key_from_file(self, filepath: Path, use_known_keys: bool = True) -> Optional[bytes]:
        """
        Try to extract the encryption key from a .upk file
        Returns the key if found, None otherwise
        """
        if not self.is_valid_upk(filepath):
            return None
        
        try:
            with open(filepath, 'rb') as f:
                data = f.read()
            
            # Find the encrypted header region (typically first 4KB)
            header_size = min(4096, len(data))
            encrypted_header = data[:header_size]
            
            # Try known keys
            if use_known_keys:
                for key in self.KNOWN_KEYS:
                    decrypted = self.decrypt_header_ecb(encrypted_header, key)
                    if self.is_valid_decrypted_header(decrypted):
                        return key
            
            # Brute force approach: try common key patterns
            # This is computationally expensive but sometimes necessary
            print(f"  Attempting to extract key from: {filepath.name}")
            
            # You would need to implement key derivation or use known plaintext attacks
            # For now, we'll use a simpler approach: check if file has unencrypted regions
            
            return None
            
        except Exception as e:
            print(f"    Error: {e}")
            return None
    
    def scan_directory(self, rl_path: Path, recursive: bool = True) -> List[Path]:
        """Scan for all .upk files in Rocket League directory"""
        print(f"Scanning for .upk files in: {rl_path}")
        
        if recursive:
            upk_files = list(rl_path.rglob("*.upk"))
        else:
            upk_files = list(rl_path.glob("*.upk"))
        
        print(f"Found {len(upk_files)} .upk files")
        return upk_files
    
    def analyze_key_distribution(self, keys_txt_path: Path) -> Dict[str, int]:
        """Analyze which keys are used most frequently"""
        key_usage: Dict[str, int] = {}
        
        if not keys_txt_path.exists():
            return key_usage
        
        with open(keys_txt_path, 'r') as f:
            keys = [line.strip() for line in f if line.strip()]
        
        for i, key_b64 in enumerate(keys):
            try:
                key_bytes = base64.b64decode(key_b64)
                # Count how many packages use this key
                count = 0
                with open(keys_txt_path, 'r') as f:
                    for line in f:
                        if line.strip() == key_b64:
                            count += 1
                key_usage[key_b64] = count
            except:
                pass
        
        return key_usage


class KeyDatabaseUpdater:
    """Updates RL-Swapper's key database files"""
    
    def __init__(self, swapper_path: Path):
        self.swapper_path = swapper_path
        self.keys_txt = swapper_path / "keys.txt"
        self.keys_map_json = swapper_path / "keys_map.json"
        self.items_json = swapper_path / "items.json"
        
    def load_existing_keys(self) -> List[str]:
        """Load existing keys from keys.txt"""
        if not self.keys_txt.exists():
            return []
        
        with open(self.keys_txt, 'r') as f:
            return [line.strip() for line in f if line.strip()]
    
    def load_existing_map(self) -> Dict[str, any]:
        """Load existing key map from keys_map.json"""
        if not self.keys_map_json.exists():
            return {}
        
        with open(self.keys_map_json, 'r') as f:
            return json.load(f)
    
    def add_new_keys(self, new_keys: List[str], key_to_package_map: Dict[str, str]) -> bool:
        """
        Add new keys to keys.txt and update keys_map.json
        
        Args:
            new_keys: List of base64-encoded AES-256 keys
            key_to_package_map: Mapping of package names to keys
        """
        existing_keys = self.load_existing_keys()
        existing_map = self.load_existing_map()
        
        # Filter out duplicate keys
        existing_keys_set = set(existing_keys)
        new_keys_unique = [k for k in new_keys if k not in existing_keys_set]
        
        if not new_keys_unique:
            print("No new keys to add")
            return True
        
        # Append new keys to keys.txt
        print(f"Adding {len(new_keys_unique)} new keys to keys.txt")
        with open(self.keys_txt, 'a') as f:
            for key in new_keys_unique:
                f.write(f"{key}\n")
        
        # Update keys_map.json with package -> key index mapping
        print("Updating keys_map.json...")
        key_to_index = {k: i for i, k in enumerate(existing_keys)}
        
        for package_name, key_b64 in key_to_package_map.items():
            if key_b64 in new_keys_unique:
                # Get the index of this key in the updated keys.txt
                all_keys = existing_keys + new_keys_unique
                key_index = all_keys.index(key_b64)
                existing_map[package_name.lower()] = key_index
        
        # Save updated map
        with open(self.keys_map_json, 'w') as f:
            json.dump(existing_map, f, indent=2)
        
        print(f"Successfully added {len(new_keys_unique)} new keys")
        return True
    
    def generate_item_entry(self, asset_package: str, asset_path: str, 
                            product_name: str, quality: str, slot: str) -> Dict:
        """Generate a new item entry for items.json"""
        return {
            "AssetPackage": asset_package,
            "AssetPath": asset_path,
            "ID": 0,  # Will be auto-assigned
            "Product": product_name,
            "Quality": quality,
            "Slot": slot,
            "UnlockMethod": "UnlockMethod_Online"
        }
    
    def update_items_json(self, new_items: List[Dict]) -> bool:
        """Add new items to items.json"""
        if not self.items_json.exists():
            print(f"Warning: {self.items_json} not found")
            return False
        
        with open(self.items_json, 'r') as f:
            data = json.load(f)


def extract_keys_from_game(rl_install_path: str, output_dir: str = ".", keys_path: Optional[str] = None):
    """
    Main function to extract keys from a Rocket League installation
    
    Args:
        rl_install_path: Path to Rocket League installation
        output_dir: Directory to save extracted keys
        keys_path: Path to existing keys.txt to load known keys for verification
    """
    rl_path = Path(rl_install_path)
    
    if not rl_path.exists():
        print(f"Error: Path does not exist: {rl_path}")
        return
    
    extractor = AESKeyExtractor(keys_path)
    upk_files = extractor.scan_directory(rl_path)
    
    extracted_keys = {}
    used_keys = set()
    unknown_files = []
    
    print(f"\nVerifying keys against {len(upk_files)} .upk files...")
    print(f"Testing with {len(extractor.KNOWN_KEYS)} known keys\n")
    
    # Process all files to find which keys are actually used
    for idx, upk_file in enumerate(upk_files):
        if idx % 1000 == 0:
            print(f"  Progress: {idx}/{len(upk_files)} files checked, {len(used_keys)} unique keys found")
        
        key = extractor.extract_key_from_file(upk_file)
        if key:
            key_b64 = base64.b64encode(key).decode('utf-8')
            package_name = upk_file.stem.lower()
            extracted_keys[package_name] = key_b64
            used_keys.add(key_b64)
        else:
            unknown_files.append(str(upk_file))
    
    print(f"\n{'='*50}")
    print(f"RESULTS:")
    print(f"{'='*50}")
    print(f"Total .upk files scanned: {len(upk_files)}")
    print(f"Files with known keys: {len(extracted_keys)}")
    print(f"Files with unknown keys: {len(unknown_files)}")
    print(f"Unique keys found: {len(used_keys)}")
    
    if keys_path:
        # Check if all known keys are used
        with open(keys_path, 'r') as f:
            all_known_keys = set(line.strip() for line in f if line.strip())
        
        unused_keys = all_known_keys - used_keys
        print(f"\nKeys in keys.txt: {len(all_known_keys)}")
        print(f"Keys actually used: {len(used_keys)}")
        print(f"Unused keys in keys.txt: {len(unused_keys)}")
        
        if unused_keys:
            print(f"\nWarning: {len(unused_keys)} keys in keys.txt are not used by any scanned file!")
    
    if unknown_files:
        print(f"\nWarning: {len(unknown_files)} files could not be decrypted with known keys")
        print("These files may use new keys not in keys.txt")
    
    # Save extracted keys
    output_path = Path(output_dir)
    output_path.mkdir(parents=True, exist_ok=True)
    
    keys_file = output_path / "extracted_keys.txt"
    with open(keys_file, 'w') as f:
        for key in used_keys:
            f.write(f"{key}\n")
    
    map_file = output_path / "extracted_keys_map.json"
    with open(map_file, 'w') as f:
        json.dump(extracted_keys, f, indent=2)
    
    print(f"\nKeys saved to: {keys_file}")
    print(f"Map saved to: {map_file}")



def update_swapper_keys(swapper_path: str, new_keys_file: str):
    """
    Update RL-Swapper with newly extracted keys
    
    Args:
        swapper_path: Path to RL-Swapper directory
        new_keys_file: Path to file containing new keys
    """
    swapper = Path(swapper_path)
    updater = KeyDatabaseUpdater(swapper)
    
    # Load new keys
    with open(new_keys_file, 'r') as f:
        new_keys = [line.strip() for line in f if line.strip()]
    
    # Load key-to-package mapping
    map_file = Path(new_keys_file).parent / "extracted_keys_map.json"
    key_to_package = {}
    if map_file.exists():
        with open(map_file, 'r') as f:
            key_to_package = json.load(f)
    
    # Reverse map: package -> key
    package_to_key = {}
    for package, key in key_to_package.items():
        package_to_key[package] = key
    
    updater.add_new_keys(new_keys, package_to_key)


def analyze_keys(swapper_path: str):
    """Analyze current key distribution in RL-Swapper"""
    swapper = Path(swapper_path)
    updater = KeyDatabaseUpdater(swapper)
    
    keys = updater.load_existing_keys()
    key_map = updater.load_existing_map()
    
    print(f"Total keys in keys.txt: {len(keys)}")
    print(f"Total packages in keys_map.json: {len(key_map)}")
    
    # Count key usage
    key_counts: Dict[str, int] = {}
    for package, key in key_map.items():
        if isinstance(key, str):
            key_counts[key] = key_counts.get(key, 0) + 1
        elif isinstance(key, int) and key < len(keys):
            key_b64 = keys[key]
            key_counts[key_b64] = key_counts.get(key_b64, 0) + 1
    
    # Show most used keys
    print("\nMost commonly used keys:")
    for key, count in sorted(key_counts.items(), key=lambda x: x[1], reverse=True)[:10]:
        print(f"  {key[:20]}... : {count} packages")


def main():
    parser = argparse.ArgumentParser(
        description='RL-Swapper Key Extractor and Updater Tool',
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  # Extract keys from Rocket League installation
  python rl_key_extractor.py --extract "C:\\Program Files (x86)\\Steam\\steamapps\\common\\RocketLeague\\Binaries\\Win64"
  
  # Extract keys using existing keys.txt for verification
  python rl_key_extractor.py --extract "C:\\Program Files\\Epic Games\\rocketleague" --keys "C:\\Users\\c\\Desktop\\RL-Swapper\\keys.txt"
  
  # Update RL-Swapper with new keys
  python rl_key_extractor.py --update-keys "C:\\path\\to\\RL-Swapper" "extracted_keys.txt"
  
  # Analyze current key database
  python rl_key_extractor.py --analyze "C:\\path\\to\\RL-Swapper"
        """
    )
    
    parser.add_argument('--extract', type=str, help='Path to Rocket League installation')
    parser.add_argument('--update-keys', nargs=2, metavar=('SWAPPER_PATH', 'KEYS_FILE'), 
                        help='Update RL-Swapper with new keys')
    parser.add_argument('--analyze', type=str, help='Analyze RL-Swapper key database')
    parser.add_argument('--output', type=str, default='.', help='Output directory for extracted keys')
    parser.add_argument('--keys', type=str, help='Path to existing keys.txt to load known keys for verification')
    
    args = parser.parse_args()
    
    if args.extract:
        extract_keys_from_game(args.extract, args.output, args.keys)
    elif args.update_keys:
        update_swapper_keys(args.update_keys[0], args.update_keys[1])
    elif args.analyze:
        analyze_keys(args.analyze)
    else:
        parser.print_help()


if __name__ == '__main__':
    main()

