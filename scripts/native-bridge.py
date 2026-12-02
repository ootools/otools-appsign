"""Test/CLI harness for the real OTools native ABI; never an application service."""
import argparse
import ctypes
import json
import sys
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument('--library', required=True)
parser.add_argument('--plugin-dir', required=True)
parser.add_argument('--data-dir', required=True)
args = parser.parse_args()
library = ctypes.CDLL(str(Path(args.library).resolve()))
library.otools_plugin_invoke.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
library.otools_plugin_invoke.restype = ctypes.c_void_p
library.otools_plugin_free.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
library.otools_plugin_free.restype = None

def invoke(request):
    request = {**request, 'pluginDir': str(Path(args.plugin_dir).resolve()), 'pluginDataDir': str(Path(args.data_dir).resolve())}
    data = json.dumps(request, ensure_ascii=False).encode('utf-8')
    buffer = ctypes.create_string_buffer(data)
    length = ctypes.c_size_t()
    pointer = library.otools_plugin_invoke(buffer, len(data), ctypes.byref(length))
    if not pointer:
        raise RuntimeError('Native plugin returned an empty response')
    try:
        return json.loads(ctypes.string_at(pointer, length.value).decode('utf-8'))
    finally:
        library.otools_plugin_free(pointer, length.value)

try:
    for line in sys.stdin.buffer:
        try:
            result = invoke(json.loads(line))
        except Exception:
            result = {'ok': False, 'error': 'Native ABI harness failed'}
        sys.stdout.buffer.write(json.dumps(result, ensure_ascii=False).encode('utf-8') + b'\n')
        sys.stdout.buffer.flush()
finally:
    invoke({'method': '__otools_shutdown__', 'payload': {}})
