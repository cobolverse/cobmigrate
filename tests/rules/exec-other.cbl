       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 N PIC 9.
       PROCEDURE DIVISION.
       MAIN-PARA.
           EXEC HTML
               <p>hello</p>
           END-EXEC
           STOP RUN.
