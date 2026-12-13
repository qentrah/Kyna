"""Execute the real service contract in an isolated local PostgreSQL cluster."""
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/benchmark/platform"))
from services import postgres

if __name__ == "__main__":
    with postgres() as env:
        subprocess.run([sys.argv[1], "--exact", "live_postgres_binds_scalars_and_decodes_rows"],
                       env=env, check=True, timeout=30)
