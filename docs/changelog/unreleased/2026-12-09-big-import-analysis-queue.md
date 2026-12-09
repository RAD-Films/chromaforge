## Performance

- **Large batches stay within memory:** skin and teeth analyses queue behind one activity row and run two at a time, instead of one thread per photo. A new **Stop all** stops every background task. (#1973)
