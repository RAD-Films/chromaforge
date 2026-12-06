## Performance

- **A photo's camera tone is fitted once:** a raw whose camera profile has no tone curve of its own keeps the tone the photo has without the profile, and finding it takes about 5 core-seconds on a 45 MP raw. The curve is now kept in memory and in the library's `tone-fits` folder, so the preview, the 1:1 view and the export of the same photo share one fit. A change to the photo, its profile, lens or process fits it again (#2017).
