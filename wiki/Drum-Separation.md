hitsounds-rs can separate a song's drums, so you can hear just the part you are
hitsounding. It's optional: you can import a stem made in any other tool instead.

## Make the model (once)

Separation needs a model file. hitsounds-rs can't ship it, because the licence of its
weights (HT-Demucs FT, by Meta) isn't clear. The app gives you a script that makes it.

1. In **App settings** > **Setup & Libraries** > **Drum separation model**, click **Make
   the model script…**.
2. Run the script. On Windows, right-click `make-drums-model.ps1` and choose **Run with
   PowerShell**. On macOS and Linux, run `./make-drums-model.sh` in a terminal. It downloads
   about 1 GB of tools, makes the model (185 MB) and removes the tools again. If
   [uv](https://docs.astral.sh/uv/) is missing, it offers to install it.
3. When it says **Done**, go back to App settings and click **Use this model**.

To make it by hand, follow the
[export README](https://github.com/SEApodEErman/hitsounds-rs/tree/main/tools/demucs-export),
then pick the file with **Choose model…**.

## Separate a song

1. Open your project and click **Stem** in the **Listen to** row.
2. Choose **Separate drums from song**. To use a stem you already have, choose **Import
   drum stem…**.
3. Keep working while it runs.

Press **T** to switch between the song and the stem.

## Good to know

- It runs on your CPU and takes about half the song's length on a 6-core desktop.
- If the song file changes, the app offers to separate it again.
- An imported stem must have the same length and offset as the song.
