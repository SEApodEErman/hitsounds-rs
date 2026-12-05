hitsounds-rs can separate a song's drums into a stem, so you hear the drums you are
hitsounding instead of the full mix. This is optional: you can import a stem from any
other tool instead.

## Why you make the model yourself

Separation uses the drums model of **HT-Demucs FT** (Meta's Demucs, MIT). The licence of
its trained weights isn't clear, so hitsounds-rs never ships, hosts or downloads them.
You convert the official model to a file once, with a script hitsounds-rs gives you,
and point hitsounds-rs at it.

## Make the model file (once)

1. **App settings** > **Setup & Libraries** > **Drum separation model** > **Make the
   model script…** (or **Make model…** on the home screen). Explorer opens on `make-drums-model.ps1`.
2. Right-click it and choose **Run with PowerShell**. It needs
   [uv](https://docs.astral.sh/uv/) and offers to install it for you. It downloads the
   official weights (80 MB) and about 1 GB of Python tools, writes
   `htdemucs_ft_drums.onnx` (185 MB), checks it, and removes the tools. Expect a few
   minutes.
3. When the window says **Done**, go back to App settings and click **Use this model**.

### By hand

You need Python 3.12 and [uv](https://docs.astral.sh/uv/). From a copy of the
repository:

```sh
cd tools/demucs-export
uv venv --python 3.12 .venv
uv pip install --python .venv/Scripts/python.exe --require-hashes -r requirements.txt
.venv/Scripts/python.exe export_drums_onnx.py --out htdemucs_ft_drums.onnx
```

Every package is pinned to a version and checked against its hash. The script
downloads the official weights (80 MB) from a pinned commit, checks their SHA-256 and
writes `htdemucs_ft_drums.onnx` (185 MB). Keep the file somewhere permanent. The
[export README](https://github.com/SEApodEErman/hitsounds-rs/tree/main/tools/demucs-export)
has the details and a check you can run.

## Use it

1. **App settings** > **Setup & Libraries** > **Drum separation model** > **Use this
   model**, or **Choose model…** for a file made by hand. hitsounds-rs loads it once to
   check that it's the drums model.
2. Open a project, then **Project settings** > **Drum stem** > **Separate from song**.
   New projects offer it right after they're created. In the editor, clicking **Stem** in
   the **Listen to** row also offers **Separate drums from song** and **Import drum
   stem…** while there's no stem yet. Without a model it offers **Set up drums model…**
   instead, which opens the right page of App settings.
3. A progress card shows the segments and the time left. You can keep editing and
   playing while it runs, or cancel it.

The stem is saved as `stems\drums.ogg` in the project and lines up with the song.
Press **T** to switch between the song and the stem.

## Good to know

- It runs on the CPU. Expect roughly half the song's length on a 6-core desktop CPU.
- Separating the same song with the same model again reuses the stem.
- If the mapset's song changes, hitsounds-rs says the stem is out of date and offers to
  separate it again.
- Before 0.1.0-beta.2, some Ogg Vorbis songs were decoded a little short. A stem
  separated from such a decode doesn't match the song's length, so hitsounds-rs marks
  it out of date and makes **Separate again** the main choice.
- Applying a stem is one undo step.
